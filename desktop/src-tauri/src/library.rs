use crate::settings::{discover, Settings};
use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;
use url::Url;
use uuid::Uuid;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const ZIP_LIMIT: u64 = 3 * 1024 * 1024 * 1024;
const EXTRACT_LIMIT: u64 = 10 * 1024 * 1024 * 1024;
fn now() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}
fn io_error(_: std::io::Error) -> String {
    "Không đọc/ghi được dữ liệu. Kiểm tra quyền và dung lượng ổ đĩa.".into()
}
fn stopped(token: &CancellationToken) -> Result<(), String> {
    if token.is_cancelled() {
        Err("Đã hủy tải.".into())
    } else {
        Ok(())
    }
}

async fn select_first_valid<T: Send + 'static>(
    mut tasks: tokio::task::JoinSet<Result<T, String>>,
    cancel: &CancellationToken,
) -> Result<T, String> {
    let mut errors = Vec::new();
    let mut winner = None;
    while let Some(result) = tasks.join_next().await {
        match result {
            Ok(Ok(value)) => {
                winner = Some(value);
                break;
            }
            Ok(Err(error)) => errors.push(error),
            Err(_) => errors.push("source task failed".into()),
        }
    }
    cancel.cancel();
    // Await cancellation, including blocking validation, before deleting staging.
    while tasks.join_next().await.is_some() {}
    winner.ok_or_else(|| format!("All sources failed: {}", errors.join(" | ")))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub job_id: String,
    pub item_id: String,
    pub title: String,
    pub state: String,
    pub message: String,
    pub bytes: u64,
    pub total: u64,
    #[serde(default)]
    pub folder: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    pub created_at: String,
    pub updated_at: String,
    #[serde(default)]
    pub destination: PathBuf,
    #[serde(default)]
    pub mode: String,
}
struct Inner {
    jobs: Mutex<Vec<Job>>,
    settings: Mutex<Settings>,
    tokens: Mutex<HashMap<String, CancellationToken>>,
    active: AtomicBool,
    data: PathBuf,
    downloads: PathBuf,
    client: Client,
}
#[derive(Clone)]
pub struct Library(Arc<Inner>);

pub fn parse_id(input: &str) -> Result<String, String> {
    let value = input.trim();
    let valid = |s: &str| {
        s.len() >= 6
            && s.len() <= 20
            && !s.starts_with('0')
            && s.bytes().all(|b| b.is_ascii_digit())
    };
    if valid(value) {
        return Ok(value.into());
    }
    if value.len() > 1000 {
        return Err("Link quá dài.".into());
    }
    let url =
        Url::parse(value).map_err(|_| "Dán link Steam Workshop hoặc ID hợp lệ.".to_string())?;
    if url.scheme() != "https"
        || url.host_str() != Some("steamcommunity.com")
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || ![
            "/sharedfiles/filedetails/",
            "/sharedfiles/filedetails",
            "/workshop/filedetails/",
            "/workshop/filedetails",
        ]
        .contains(&url.path())
    {
        return Err("Chỉ nhận link chi tiết wallpaper trên steamcommunity.com.".into());
    }
    let id = url
        .query_pairs()
        .find(|(k, _)| k == "id")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    if !valid(&id) {
        return Err("Link thiếu ID Workshop hợp lệ.".into());
    }
    Ok(id)
}
fn terminal(state: &str) -> bool {
    ["ready", "error", "cancelled"].contains(&state)
}
impl Library {
    pub fn new(data: PathBuf, downloads: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(data.join("staging")).map_err(io_error)?;
        fs::create_dir_all(&downloads).map_err(io_error)?;
        let mut jobs: Vec<Job> = fs::read(data.join("jobs.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        jobs.retain(|j| Uuid::parse_str(&j.job_id).is_ok() && parse_id(&j.item_id).is_ok());
        jobs.truncate(100);
        for job in &mut jobs {
            if !terminal(&job.state) {
                job.state = "error".into();
                job.message = "Lượt tải trước bị gián đoạn. Bấm thử lại.".into()
            }
            if job.state == "ready" {
                let root = if job.destination.as_os_str().is_empty() {
                    downloads.join(&job.job_id).join(&job.item_id)
                } else {
                    job.destination.join(&job.item_id)
                };
                if root.join("project.json").is_file() {
                    job.folder = root.to_string_lossy().into()
                } else {
                    job.state = "error".into();
                    job.message =
                        "Bộ file đã được di chuyển hoặc xóa. Bấm thử lại để tải mới.".into()
                }
            }
        }
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(35))
            .user_agent("WallDrop/0.1")
            .build()
            .map_err(|_| "Không khởi tạo được kết nối mạng.")?;
        let settings = Settings::load(&data, downloads.clone());
        let lib = Self(Arc::new(Inner {
            jobs: Mutex::new(jobs),
            settings: Mutex::new(settings),
            tokens: Mutex::new(HashMap::new()),
            active: AtomicBool::new(false),
            data,
            downloads,
            client,
        }));
        lib.persist(&lib.0.jobs.lock().unwrap())?;
        Ok(lib)
    }
    fn persist(&self, jobs: &[Job]) -> Result<(), String> {
        let encoded = serde_json::to_vec_pretty(jobs)
            .map_err(|_| "Không lưu được danh sách tải.".to_string())?;
        let target = self.0.data.join("jobs.json");
        let temporary = self.0.data.join("jobs.json.tmp");
        fs::write(&temporary, encoded).map_err(io_error)?;
        fs::rename(temporary, target).map_err(io_error)
    }
    pub fn jobs(&self) -> Vec<Job> {
        self.0.jobs.lock().unwrap().clone()
    }
    pub fn language(&self) -> String {
        self.0.settings.lock().unwrap().language.clone()
    }
    pub fn current_destination(&self) -> PathBuf {
        let s = self.0.settings.lock().unwrap();
        if s.mode == "install" {
            s.engine_dir
                .clone()
                .unwrap_or_else(|| s.download_dir.clone())
        } else {
            s.download_dir.clone()
        }
    }
    pub fn preferences(&self, patch: Option<Value>) -> Result<Value, String> {
        let mut settings = self.0.settings.lock().unwrap();
        if let Some(v) = patch {
            if let Some(lang) = v["language"].as_str() {
                if !["en", "vi"].contains(&lang) {
                    return Err("Ngôn ngữ không hợp lệ.".into());
                }
                settings.language = lang.into()
            }
            if let Some(mode) = v["mode"].as_str() {
                if !["install", "download"].contains(&mode) {
                    return Err("Chế độ lưu không hợp lệ.".into());
                }
                settings.mode = mode.into()
            }
            if let Some(value) = v["reducedTransparency"].as_bool() {
                settings.reduced_transparency = value
            }
            settings.save(&self.0.data)?;
        }
        Ok(json!({"settings":settings.clone()}))
    }
    pub fn detect(&self) -> Value {
        let saved = self.0.settings.lock().unwrap().engine_dir.clone();
        let paths = discover(saved.as_deref());
        let mut settings = self.0.settings.lock().unwrap();
        if settings.engine_dir.is_none() {
            settings.engine_dir = paths.first().cloned();
            let _ = settings.save(&self.0.data);
        }
        json!({"candidates":paths,"settings":settings.clone()})
    }
    pub fn choose_folder(&self, folder: PathBuf) -> Result<(), String> {
        if !folder.is_absolute() || !folder.is_dir() {
            return Err("Thư mục không hợp lệ.".into());
        }
        let mut s = self.0.settings.lock().unwrap();
        if s.mode == "install" {
            let normalized = if folder.join("projects/myprojects").is_dir() {
                folder.join("projects/myprojects")
            } else {
                folder
            };
            s.engine_dir = Some(normalized);
            s.install_confirmed = true
        } else {
            s.download_dir = folder;
            s.download_confirmed = true
        }
        s.save(&self.0.data)
    }
    pub fn confirm_destination(&self, candidate: Option<&str>) -> Result<(), String> {
        let mut s = self.0.settings.lock().unwrap();
        if s.mode == "install" {
            let candidates = discover(s.engine_dir.as_deref());
            let chosen = candidate
                .map(PathBuf::from)
                .or_else(|| s.engine_dir.clone())
                .ok_or("Chưa tìm thấy Wallpaper Engine. Hãy chọn thư mục bằng tay.")?;
            if !candidates.iter().any(|p| {
                p.to_string_lossy()
                    .eq_ignore_ascii_case(&chosen.to_string_lossy())
            }) {
                return Err("Thư mục dò được không còn tồn tại. Hãy chọn lại.".into());
            }
            s.engine_dir = Some(chosen);
            s.install_confirmed = true
        } else {
            fs::create_dir_all(&s.download_dir).map_err(io_error)?;
            s.download_confirmed = true
        }
        s.save(&self.0.data)
    }
    fn update(&self, id: &str, f: impl FnOnce(&mut Job)) {
        let mut jobs = self.0.jobs.lock().unwrap();
        if let Some(j) = jobs.iter_mut().find(|j| j.job_id == id) {
            f(j);
            j.updated_at = now()
        }
        if let Err(e) = self.persist(&jobs) {
            eprintln!("{e}")
        }
    }
    pub fn add(&self, input: &str) -> Result<Job, String> {
        let item = parse_id(input)?;
        let settings = self.0.settings.lock().unwrap().clone();
        let destination = settings.destination()?;
        let mut jobs = self.0.jobs.lock().unwrap();
        if let Some(j) = jobs.iter().find(|j| {
            j.item_id == item
                && j.destination == destination
                && !matches!(j.state.as_str(), "error" | "cancelled")
        }) {
            return Ok(j.clone());
        }
        if jobs.iter().filter(|j| !terminal(&j.state)).count() >= 20 {
            return Err("Hàng đợi đã đủ 20 mục.".into());
        }
        if jobs.len() >= 100 {
            if let Some(i) = jobs.iter().rposition(|j| terminal(&j.state)) {
                jobs.remove(i);
            }
        }
        if destination.join(&item).exists() {
            return Err(
                "Thư mục ID này đã tồn tại. Đổi nơi lưu hoặc di chuyển bản cũ trước khi tải."
                    .into(),
            );
        }
        let job = Job {
            job_id: Uuid::new_v4().to_string(),
            item_id: item.clone(),
            title: format!("Workshop {item}"),
            state: "queued".into(),
            message: "Đang chờ tải".into(),
            bytes: 0,
            total: 0,
            folder: String::new(),
            kind: String::new(),
            created_at: now(),
            updated_at: now(),
            destination,
            mode: settings.mode,
        };
        jobs.insert(0, job.clone());
        self.persist(&jobs)?;
        drop(jobs);
        self.wake();
        Ok(job)
    }
    pub fn cancel(&self, id: &str) -> Result<Job, String> {
        let mut jobs = self.0.jobs.lock().unwrap();
        let job = jobs
            .iter_mut()
            .find(|j| j.job_id == id)
            .ok_or("Không tìm thấy lượt tải.")?;
        if !terminal(&job.state) {
            if let Some(token) = self.0.tokens.lock().unwrap().get(id) {
                token.cancel()
            }
            job.state = "cancelled".into();
            job.message = "Đã hủy tải.".into()
        }
        let result = job.clone();
        self.persist(&jobs)?;
        Ok(result)
    }
    pub fn dismiss(&self, id: &str) -> Result<(), String> {
        let mut jobs = self.0.jobs.lock().unwrap();
        let i = jobs
            .iter()
            .position(|j| j.job_id == id)
            .ok_or("Không tìm thấy lượt tải.")?;
        if !matches!(jobs[i].state.as_str(), "error" | "cancelled") {
            return Err("Chỉ ẩn được lượt lỗi hoặc đã hủy.".into());
        }
        jobs.remove(i);
        self.persist(&jobs)
    }
    fn ready(&self, id: &str) -> Result<Job, String> {
        if Uuid::parse_str(id).is_err() {
            return Err("ID lượt tải không hợp lệ.".into());
        }
        self.jobs()
            .into_iter()
            .find(|j| j.job_id == id && j.state == "ready")
            .ok_or("Bộ file chưa sẵn sàng.".into())
    }
    pub fn zip_path(&self, id: &str) -> Result<PathBuf, String> {
        let j = self.ready(id)?;
        let p = self
            .0
            .data
            .join("packages")
            .join(id)
            .join(format!("{}.zip", j.item_id));
        if !p.is_file() {
            return Err("Không tìm thấy ZIP. Có thể tệp đã được di chuyển.".into());
        }
        Ok(p)
    }
    pub fn open_folder(&self, id: &str) -> Result<(), String> {
        let j = self.ready(id)?;
        let p = if j.destination.as_os_str().is_empty() {
            self.0.downloads.join(id).join(j.item_id)
        } else {
            j.destination.join(j.item_id)
        };
        if !p.is_dir() {
            return Err("Thư mục đã được di chuyển hoặc xóa.".into());
        }
        std::process::Command::new("explorer.exe")
            .arg(p)
            .spawn()
            .map_err(io_error)?;
        Ok(())
    }
    pub fn open_link(&self, url: &str) -> Result<(), String> {
        let u = Url::parse(url).map_err(|_| "Link không hợp lệ.")?;
        if u.scheme() != "https"
            || !matches!(
                u.host_str(),
                Some("steamcommunity.com" | "help.wallpaperengine.io")
            )
            || u.username() != ""
            || u.password().is_some()
        {
            return Err("Link ngoài không được cho phép.".into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            std::process::Command::new("rundll32.exe")
                .args(["url.dll,FileProtocolHandler", u.as_str()])
                .creation_flags(0x08000000)
                .spawn()
                .map_err(io_error)?;
        }
        Ok(())
    }
    fn wake(&self) {
        if self
            .0
            .active
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let lib = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let next = {
                    let mut jobs = lib.0.jobs.lock().unwrap();
                    let j = jobs.iter_mut().rev().find(|j| j.state == "queued");
                    j.map(|j| {
                        let token = CancellationToken::new();
                        lib.0
                            .tokens
                            .lock()
                            .unwrap()
                            .insert(j.job_id.clone(), token.clone());
                        j.state = "checking".into();
                        j.message = "Đang kiểm tra link Steam Workshop…".into();
                        (j.clone(), token)
                    })
                };
                let Some((job, token)) = next else {
                    lib.0.active.store(false, Ordering::SeqCst);
                    let queued = lib
                        .0
                        .jobs
                        .lock()
                        .unwrap()
                        .iter()
                        .any(|j| j.state == "queued");
                    if queued
                        && lib
                            .0
                            .active
                            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                            .is_ok()
                    {
                        continue;
                    }
                    break;
                };
                let result = lib.execute(&job, &token).await;
                if let Err(message) = result {
                    lib.update(&job.job_id, |j| {
                        j.state = if token.is_cancelled() {
                            "cancelled"
                        } else {
                            "error"
                        }
                        .into();
                        j.message = message
                    })
                }
                lib.0.tokens.lock().unwrap().remove(&job.job_id);
                let stage = job.destination.join(".walldrop-staging").join(&job.job_id);
                let _ = tokio::fs::remove_dir_all(stage).await;
            }
        });
    }
    async fn request(
        &self,
        builder: RequestBuilder,
        token: &CancellationToken,
    ) -> Result<Response, String> {
        tokio::select! {_ = token.cancelled()=>Err("Đã hủy tải.".into()),r=builder.send()=>r.map_err(|_|"Kết nối nguồn tải bị lỗi hoặc quá thời gian. Thử lại sau.".into())}
    }
    async fn execute(&self, job: &Job, token: &CancellationToken) -> Result<(), String> {
        let id = &job.job_id;
        let stage = job.destination.join(".walldrop-staging").join(id);
        tokio::fs::create_dir_all(&stage).await.map_err(io_error)?;
        let r=self.request(self.0.client.post("https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/").form(&[("itemcount","1"),("publishedfileids[0]",job.item_id.as_str())]).timeout(Duration::from_secs(25)),token).await?;
        if !r.status().is_success() {
            return Err(format!("Steam không trả thông tin (HTTP {}).", r.status()));
        }
        let data: Value = r
            .json()
            .await
            .map_err(|_| "Steam trả thông tin không hợp lệ.")?;
        let d = &data["response"]["publishedfiledetails"][0];
        if d["result"].as_i64() != Some(1) {
            return Err("Item có thể riêng tư, đã bị xóa hoặc bị giới hạn.".into());
        }
        if d["consumer_app_id"].as_i64() != Some(431960) {
            return Err("Link này không thuộc Wallpaper Engine.".into());
        }
        if d["file_type"].as_i64() == Some(2) {
            return Err("Chưa hỗ trợ collection. Hãy dán link từng wallpaper.".into());
        }
        self.update(id, |j| {
            j.title = d["title"]
                .as_str()
                .unwrap_or(&job.item_id)
                .chars()
                .take(200)
                .collect()
        });
        let archive = self.race_sources(job, &d, &stage, token).await?;
        self.update(id, |j| {
            j.state = "verifying".into();
            j.message = "Đang kiểm tra ZIP và bộ file wallpaper…".into()
        });
        let output = self.0.data.join("packages").join(id);
        let archive2 = archive.clone();
        let stage2 = stage.join("unpacked");
        let output2 = output.clone();
        let item = job.item_id.clone();
        let destination = job.destination.clone();
        let cancel = token.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            prepare(&archive2, &stage2, &output2, &item, &destination, &cancel)
        })
        .await
        .map_err(|_| "Không xử lý được bộ file wallpaper.")?;
        let (kind, folder) = match result {
            Ok(r) => r,
            Err(e) => {
                let _ = tokio::fs::remove_dir_all(output).await;
                return Err(e);
            }
        };
        self.update(id, |j| {
            j.state = "ready".into();
            j.message = "Đã tải và kiểm tra bộ file. Sẵn sàng chép vào Wallpaper Engine.".into();
            j.kind = kind;
            j.folder = folder.to_string_lossy().into()
        });
        Ok(())
    }
    async fn race_sources(
        &self,
        job: &Job,
        metadata: &Value,
        stage: &Path,
        token: &CancellationToken,
    ) -> Result<PathBuf, String> {
        let race = token.child_token();
        let mut tasks = tokio::task::JoinSet::new();
        let direct = metadata["file_url"].as_str().unwrap_or("").to_owned();
        let lib = self.clone();
        let j = job.clone();
        let dir = stage.to_path_buf();
        let cancel = race.clone();
        tasks.spawn(async move {
            if direct.is_empty() {
                return Err("Steam Direct: no public file URL for this item".to_owned());
            }
            lib.checked_candidate(&j, &direct, &dir.join("steam"), &cancel)
                .await
                .map_err(|e| format!("Steam Direct: {e}"))
        });
        let lib = self.clone();
        let j = job.clone();
        let dir = stage.to_path_buf();
        let cancel = race.clone();
        tasks.spawn(async move {
            let urls = lib
                .source(&j, &cancel)
                .await
                .map_err(|e| format!("GGNetwork: {e}"))?;
            let mirrors = cancel.child_token();
            let mut downloads = tokio::task::JoinSet::new();
            for (i, url) in urls.into_iter().enumerate() {
                let lib = lib.clone();
                let j = j.clone();
                let folder = dir.join(format!("gg-{i}"));
                let token = mirrors.clone();
                downloads
                    .spawn(async move { lib.checked_candidate(&j, &url, &folder, &token).await });
            }
            select_first_valid(downloads, &mirrors)
                .await
                .map_err(|e| format!("GGNetwork: {e}"))
        });
        let result = select_first_valid(tasks, &race).await;
        stopped(token)?;
        result
    }

    async fn checked_candidate(
        &self,
        job: &Job,
        url: &str,
        folder: &Path,
        token: &CancellationToken,
    ) -> Result<PathBuf, String> {
        tokio::fs::create_dir_all(folder).await.map_err(io_error)?;
        let archive = folder.join("source.zip");
        self.transfer(job, url, &archive, token).await?;
        let zip = archive.clone();
        let out = folder.join("verified");
        let cancel = token.clone();
        tauri::async_runtime::spawn_blocking(move || {
            extract(&zip, &out, &cancel)?;
            let root = find_project(&out, 0)?.ok_or("Gói không có project.json.")?;
            validate(&root)?;
            stopped(&cancel)
        })
        .await
        .map_err(|_| "Validation task failed".to_owned())??;
        stopped(token)?;
        Ok(archive)
    }
    async fn source(&self, job: &Job, token: &CancellationToken) -> Result<Vec<String>, String> {
        for _ in 0..40 {
            let r=self.request(self.0.client.post("https://api.ggntw.com/steam.request").json(&json!({"url":format!("https://steamcommunity.com/sharedfiles/filedetails/?id={}",job.item_id)})).timeout(Duration::from_secs(25)),token).await?;
            if !r.status().is_success() {
                return Err(format!("GGNetwork không sẵn sàng (HTTP {}).", r.status()));
            }
            let d: Value = r
                .json()
                .await
                .map_err(|_| "Nguồn tải trả thông tin không hợp lệ.")?;
            if let Some(raw) = d["url"].as_str() {
                if Url::parse(raw)
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .as_deref()
                    == Some("ouo.io")
                {
                    return Err(
                        "Nguồn yêu cầu xác minh liên kết trong trình duyệt trước khi tải.".into(),
                    );
                }
                let url = provider_url(raw)?;
                if url.host_str() == Some("ggntw.com") && url.path().starts_with("/download/") {
                    let key = url.path().trim_start_matches("/download/");
                    if key.len() < 20
                        || key.len() > 300
                        || !key
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                    {
                        return Err("Link tải sai cấu trúc.".into());
                    }
                    return Ok(vec![
                        format!("https://cdn.ggntw.com/{key}"),
                        format!("https://hk-cdn.ggntw.com/{key}"),
                    ]);
                }
                return Ok(vec![url.to_string()]);
            }
            if d["result"].as_i64() == Some(10) {
                return Err("GGNetwork yêu cầu đăng nhập cho item này.".into());
            }
            if d["result"].as_i64() != Some(1) {
                return Err("GGNetwork chưa cung cấp được item này. Không có file để tải.".into());
            }
            self.update(&job.job_id, |j| {
                j.message = "Nguồn đang chuẩn bị file…".into()
            });
            tokio::select! {_=token.cancelled()=>return Err("Đã hủy tải.".into()),_=tokio::time::sleep(Duration::from_secs(3))=>{}}
        }
        Err("Nguồn chưa tạo xong file sau 2 phút. Hãy thử lại sau.".into())
    }
    async fn transfer(
        &self,
        job: &Job,
        raw: &str,
        target: &Path,
        token: &CancellationToken,
    ) -> Result<(), String> {
        self.update(&job.job_id, |j| {
            j.state = "downloading".into();
            j.message = "Đang tải và kiểm tra các nguồn song song…".into();
            j.bytes = 0;
            j.total = 0
        });
        let mut url = provider_url(raw)?;
        let mut response = None;
        for _ in 0..6 {
            let r = self.request(self.0.client.get(url.clone()), token).await?;
            if r.status().is_redirection() {
                let location = r
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or("Thiếu link chuyển tiếp.")?;
                url = provider_url(
                    url.join(location)
                        .map_err(|_| "Link chuyển tiếp không hợp lệ.")?
                        .as_str(),
                )?;
                continue;
            }
            response = Some(r);
            break;
        }
        let r = response.ok_or("Nguồn chuyển tiếp quá nhiều lần.")?;
        if !r.status().is_success() {
            return Err(format!("Máy chủ tải báo HTTP {}.", r.status()));
        }
        let mime = r
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if mime.starts_with("text/") || mime.contains("json") {
            return Err("Nguồn trả trang web thay vì gói wallpaper.".into());
        }
        let total = r.content_length().unwrap_or(0);
        if total > ZIP_LIMIT {
            return Err("Gói tải vượt giới hạn 3 GiB.".into());
        }
        self.update(&job.job_id, |j| j.total = total);
        let mut file = tokio::fs::File::create(target).await.map_err(io_error)?;
        let mut stream = r.bytes_stream();
        let mut bytes = 0;
        let mut last = std::time::Instant::now();
        loop {
            let next = tokio::select! {_=token.cancelled()=>return Err("Đã hủy tải.".into()),n=stream.next()=>n};
            let Some(chunk) = next else { break };
            let chunk = chunk.map_err(|_| "Kết nối tải bị gián đoạn. Thử lại sau.")?;
            bytes += chunk.len() as u64;
            if bytes > ZIP_LIMIT {
                return Err("Gói tải vượt 3 GiB.".into());
            }
            file.write_all(&chunk).await.map_err(io_error)?;
            if last.elapsed() > Duration::from_millis(700) {
                self.update(&job.job_id, |j| j.bytes = bytes);
                last = std::time::Instant::now()
            }
        }
        file.flush().await.map_err(io_error)?;
        drop(file);
        if total > 0 && bytes != total {
            return Err("File tải chưa đủ dữ liệu.".into());
        }
        let mut signature = [0; 4];
        File::open(target)
            .map_err(io_error)?
            .read_exact(&mut signature)
            .map_err(io_error)?;
        if signature != [80, 75, 3, 4] {
            return Err("Nguồn trả tệp không phải ZIP wallpaper.".into());
        }
        self.update(&job.job_id, |j| {
            j.bytes = bytes;
            j.total = bytes
        });
        Ok(())
    }
}
fn provider_url(raw: &str) -> Result<Url, String> {
    let u = Url::parse(raw).map_err(|_| "Link nguồn không hợp lệ.")?;
    if u.scheme() != "https"
        || !matches!(
            u.host_str(),
            Some(
                "ggntw.com"
                    | "cdn.ggntw.com"
                    | "hk-cdn.ggntw.com"
                    | "cdn.ggntw.ru"
                    | "steamusercontent.com"
                    | "steamuserimages-a.akamaihd.net"
                    | "cdn.akamai.steamusercontent.com"
                    | "cloud-3.steamusercontent.com"
                    | "cloud-4.steamusercontent.com"
            )
        )
        || u.port().is_some()
        || !u.username().is_empty()
        || u.password().is_some()
    {
        return Err("Nguồn chuyển sang máy chủ chưa hỗ trợ.".into());
    }
    Ok(u)
}
fn relative(raw: &str) -> Result<PathBuf, String> {
    let name = raw.replace('\\', "/");
    let name = name.trim_end_matches('/');
    if name.is_empty() || name.starts_with('/') || name.contains(':') {
        return Err("Đường dẫn trong gói không an toàn.".into());
    }
    for part in name.split('/') {
        let upper = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        if part.is_empty()
            || part == "."
            || part == ".."
            || (part.ends_with(' ') || part.ends_with('.'))
            || part.chars().any(|c| c < ' ' || "<>\"|?*".contains(c))
            || ["CON", "PRN", "AUX", "NUL"].contains(&upper.as_str())
            || (upper.len() == 4
                && (upper.as_bytes().starts_with(b"COM") || upper.as_bytes().starts_with(b"LPT"))
                && matches!(upper.as_bytes()[3], b'1'..=b'9'))
        {
            return Err("Gói chứa tên tệp hoặc đường dẫn không an toàn.".into());
        }
    }
    Ok(PathBuf::from(name))
}
fn extract(archive: &Path, out: &Path, token: &CancellationToken) -> Result<(), String> {
    let mut zip = ZipArchive::new(File::open(archive).map_err(io_error)?)
        .map_err(|_| "Gói ZIP không hợp lệ.")?;
    if zip.len() > 30000 {
        return Err("ZIP có quá nhiều tệp.".into());
    }
    let mut seen = HashSet::new();
    let mut size = 0u64;
    for i in 0..zip.len() {
        let e = zip
            .by_index(i)
            .map_err(|_| "Không đọc được danh sách ZIP.")?;
        let path = relative(e.name())?;
        if !seen.insert(path.to_string_lossy().to_lowercase())
            || e.unix_mode()
                .map(|m| m & 0o170000 == 0o120000)
                .unwrap_or(false)
        {
            return Err("ZIP chứa đường dẫn trùng hoặc liên kết.".into());
        }
        size = size.checked_add(e.size()).ok_or("ZIP vượt giới hạn.")?;
        if size > EXTRACT_LIMIT {
            return Err("Dữ liệu giải nén vượt 10 GiB.".into());
        }
    }
    fs::create_dir_all(out).map_err(io_error)?;
    let mut actual = 0u64;
    let mut buffer = [0u8; 65536];
    for i in 0..zip.len() {
        stopped(token)?;
        let mut e = zip.by_index(i).map_err(|_| "Không đọc được tệp ZIP.")?;
        let target = out.join(relative(e.name())?);
        if e.is_dir() {
            fs::create_dir_all(target).map_err(io_error)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(io_error)?
        }
        let mut dest = File::create(target).map_err(io_error)?;
        loop {
            stopped(token)?;
            let n = e.read(&mut buffer).map_err(|_| "Dữ liệu ZIP bị hỏng.")?;
            if n == 0 {
                break;
            }
            actual += n as u64;
            if actual > EXTRACT_LIMIT {
                return Err("Dữ liệu giải nén vượt giới hạn.".into());
            }
            dest.write_all(&buffer[..n]).map_err(io_error)?
        }
    }
    Ok(())
}
fn find_project(root: &Path, depth: usize) -> Result<Option<PathBuf>, String> {
    if root.join("project.json").is_file() {
        return Ok(Some(root.into()));
    }
    if depth >= 2 {
        return Ok(None);
    }
    let mut found = None;
    for e in fs::read_dir(root).map_err(io_error)? {
        let e = e.map_err(io_error)?;
        if e.file_type().map_err(io_error)?.is_dir() {
            if let Some(p) = find_project(&e.path(), depth + 1)? {
                if found.is_some() {
                    return Err(
                        "Gói chứa nhiều project, không xác định được wallpaper chính.".into(),
                    );
                }
                found = Some(p)
            }
        }
    }
    Ok(found)
}
fn validate(root: &Path) -> Result<String, String> {
    let p = root.join("project.json");
    if fs::metadata(&p).map_err(io_error)?.len() > 1024 * 1024 {
        return Err("project.json quá lớn.".into());
    }
    let text = fs::read_to_string(p).map_err(io_error)?;
    let data: Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|_| "project.json không hợp lệ.")?;
    let kind = data["type"].as_str().unwrap_or("").to_lowercase();
    if !["scene", "video", "web"].contains(&kind.as_str()) {
        return Err("Chỉ hỗ trợ Scene, Video, Web. Chưa hỗ trợ Application.".into());
    }
    let file = data["file"]
        .as_str()
        .ok_or("project.json thiếu file chính.")?;
    let mut main = root.join(relative(file)?);
    if !main.is_file()
        && kind == "scene"
        && main.extension().and_then(|s| s.to_str()) == Some("json")
    {
        main.set_extension("pkg");
    }
    if !main.is_file() {
        return Err("Thiếu file chính của wallpaper.".into());
    }
    if kind == "video"
        && !matches!(
            main.extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "mp4" | "webm" | "avi" | "wmv" | "mkv" | "mov" | "m4v"
        )
    {
        return Err("File video không đúng định dạng.".into());
    }
    Ok(kind)
}
fn write_zip(
    writer: &mut ZipWriter<File>,
    folder: &Path,
    base: &Path,
    id: &str,
    token: &CancellationToken,
) -> Result<(), String> {
    let mut buffer = [0u8; 65536];
    for entry in fs::read_dir(folder).map_err(io_error)? {
        stopped(token)?;
        let e = entry.map_err(io_error)?;
        let p = e.path();
        if e.file_type().map_err(io_error)?.is_dir() {
            write_zip(writer, &p, base, id, token)?
        } else {
            let name = format!(
                "{id}/{}",
                p.strip_prefix(base)
                    .map_err(|_| "Sai đường dẫn gói.")?
                    .to_string_lossy()
                    .replace('\\', "/")
            );
            writer
                .start_file(
                    name,
                    SimpleFileOptions::default()
                        .compression_method(zip::CompressionMethod::Deflated),
                )
                .map_err(|_| "Không tạo được ZIP.")?;
            let mut f = File::open(p).map_err(io_error)?;
            loop {
                stopped(token)?;
                let n = f.read(&mut buffer).map_err(io_error)?;
                if n == 0 {
                    break;
                }
                writer.write_all(&buffer[..n]).map_err(io_error)?
            }
        }
    }
    Ok(())
}
fn prepare(
    archive: &Path,
    unpacked: &Path,
    output: &Path,
    item: &str,
    destination: &Path,
    token: &CancellationToken,
) -> Result<(String, PathBuf), String> {
    extract(archive, unpacked, token)?;
    let root = find_project(unpacked, 0)?.ok_or("Gói không có project.json.")?;
    let kind = validate(&root)?;
    stopped(token)?;
    let folder = destination.join(item);
    if folder.exists() {
        return Err(
            "Thư mục ID này đã tồn tại. Đổi nơi lưu hoặc di chuyển bản cũ trước khi tải.".into(),
        );
    }
    fs::create_dir_all(output).map_err(io_error)?;
    let mut writer =
        ZipWriter::new(File::create(output.join(format!("{item}.zip"))).map_err(io_error)?);
    write_zip(&mut writer, &root, &root, item, token)?;
    writer.finish().map_err(|_| "Không hoàn tất được ZIP.")?;
    stopped(token)?;
    fs::rename(root, &folder).map_err(io_error)?;
    Ok((kind, folder))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("walldrop-test-{}", Uuid::new_v4()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn fixture_zip(path: &Path, files: &[(&str, &[u8])]) {
        let mut w = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(bytes).unwrap();
        }
        w.finish().unwrap();
    }
    #[test]
    fn publishes_packed_scene_and_refuses_existing_project() {
        let d = TestDir::new();
        let archive = d.0.join("source.zip");
        fixture_zip(
            &archive,
            &[
                (
                    "wrapped/project.json",
                    br#"{"type":"Scene","file":"scene.json"}"#,
                ),
                ("wrapped/scene.pkg", b"fixture"),
            ],
        );
        let token = CancellationToken::new();
        let (_, folder) = prepare(
            &archive,
            &d.0.join("stage"),
            &d.0.join("package"),
            "123456",
            &d.0,
            &token,
        )
        .unwrap();
        assert!(folder.join("scene.pkg").is_file());
        let mut zip = ZipArchive::new(File::open(d.0.join("package/123456.zip")).unwrap()).unwrap();
        assert!(zip.by_name("123456/project.json").is_ok());
        assert!(prepare(
            &archive,
            &d.0.join("stage2"),
            &d.0.join("package2"),
            "123456",
            &d.0,
            &token
        )
        .is_err());
        assert_eq!(fs::read(folder.join("scene.pkg")).unwrap(), b"fixture");
    }
    #[test]
    fn rejects_unsafe_archives_before_writing() {
        let d = TestDir::new();
        for (i, files) in [
            vec![("../escape", b"x".as_slice())],
            vec![("A.txt", b"a".as_slice()), ("a.txt", b"b".as_slice())],
        ]
        .iter()
        .enumerate()
        {
            let archive = d.0.join(format!("{i}.zip"));
            fixture_zip(&archive, files);
            let out = d.0.join(format!("out{i}"));
            assert!(extract(&archive, &out, &CancellationToken::new()).is_err());
            assert!(!out.exists());
        }
        assert!(!d.0.join("escape").exists());
    }
    #[test]
    fn download_cannot_start_without_destination_confirmation() {
        let d = TestDir::new();
        let lib = Library::new(d.0.join("state"), d.0.join("downloads")).unwrap();
        assert!(lib.add("2884323042").is_err());
        assert!(lib.jobs().is_empty());
    }
    #[tokio::test]
    #[ignore = "Downloads a public video through the Rust backend"]
    async fn live_rust_video() {
        let d = TestDir::new();
        let lib = Library::new(d.0.join("state"), d.0.join("downloads")).unwrap();
        lib.preferences(Some(json!({"mode":"download"}))).unwrap();
        lib.confirm_destination(None).unwrap();
        let job = lib.add("2884323042").unwrap();
        let completed = tokio::time::timeout(Duration::from_secs(240), async {
            loop {
                let current = lib
                    .jobs()
                    .into_iter()
                    .find(|j| j.job_id == job.job_id)
                    .unwrap();
                if terminal(&current.state) {
                    break current;
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(completed.state, "ready", "{}", completed.message);
        assert_eq!(completed.kind, "video");
        assert!(PathBuf::from(&completed.folder)
            .join("project.json")
            .is_file());
        let mut zip =
            ZipArchive::new(File::open(lib.zip_path(&completed.job_id).unwrap()).unwrap()).unwrap();
        assert!(zip.by_name("2884323042/project.json").is_ok());
        println!(
            "Rust download ready: {} bytes; valid project folder and ZIP",
            completed.bytes
        );
    }
    #[tokio::test]
    async fn race_waits_after_fast_failure_and_drains_loser() {
        let token = CancellationToken::new();
        let mut tasks = tokio::task::JoinSet::new();
        let barrier = Arc::new(tokio::sync::Barrier::new(4));
        let b = barrier.clone();
        tasks.spawn(async move {
            b.wait().await;
            Err("bad archive".to_string())
        });
        let b = barrier.clone();
        tasks.spawn(async move {
            b.wait().await;
            tokio::time::sleep(Duration::from_millis(10)).await;
            Ok("verified project")
        });
        let b = barrier.clone();
        let t = token.clone();
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = stopped.clone();
        tasks.spawn(async move {
            b.wait().await;
            t.cancelled().await;
            flag.store(true, Ordering::SeqCst);
            Err("cancelled".to_string())
        });
        barrier.wait().await;
        assert_eq!(
            select_first_valid(tasks, &token).await.unwrap(),
            "verified project"
        );
        assert!(stopped.load(Ordering::SeqCst));
    }
    #[tokio::test]
    async fn race_reports_every_failed_source() {
        let mut tasks = tokio::task::JoinSet::<Result<(), String>>::new();
        tasks.spawn(async { Err("Steam: no file".into()) });
        tasks.spawn(async { Err("Mirror: login required".into()) });
        let message = select_first_valid(tasks, &CancellationToken::new())
            .await
            .unwrap_err();
        assert!(message.starts_with("All sources failed:"));
        assert!(message.contains("Steam: no file"));
        assert!(message.contains("Mirror: login required"));
    }
    #[tokio::test]
    #[ignore = "Checks the requested Workshop item through real providers"]
    async fn live_requested_item_failure_report() {
        let d = TestDir::new();
        let lib = Library::new(d.0.join("state"), d.0.join("downloads")).unwrap();
        lib.preferences(Some(json!({"mode":"download"}))).unwrap();
        lib.confirm_destination(None).unwrap();
        let j = lib.add("3683176053").unwrap();
        let result = tokio::time::timeout(Duration::from_secs(240), async {
            loop {
                let j = lib
                    .jobs()
                    .into_iter()
                    .find(|x| x.job_id == j.job_id)
                    .unwrap();
                if terminal(&j.state) {
                    break j;
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await
        .unwrap();
        assert_eq!(result.state,"error","Provider availability changed; inspect the downloaded project before changing expectations");
        assert!(result.message.contains("Steam Direct:"));
        assert!(result.message.contains("GGNetwork:"));
        assert!(!d.0.join("downloads/3683176053").exists());
        println!("Requested item result: {}", result.message);
    }
    #[test]
    fn links() {
        assert_eq!(
            parse_id("https://steamcommunity.com/sharedfiles/filedetails/?id=2884323042").unwrap(),
            "2884323042"
        );
        for s in [
            "https://evil.example/?id=2884323042",
            "https://steamcommunity.com.evil.example/sharedfiles/filedetails/?id=2884323042",
            "1234567;whoami",
        ] {
            assert!(parse_id(s).is_err())
        }
    }
    #[test]
    fn archive_paths() {
        for p in [
            "../x",
            "/x",
            "C:/x",
            "safe/../../x",
            "test/CON.txt",
            "test/a ",
            "a:b",
            "a\\..\\b",
        ] {
            assert!(relative(p).is_err(), "{p}")
        }
        assert_eq!(
            relative("safe/ảnh.png").unwrap(),
            PathBuf::from("safe/ảnh.png")
        );
    }
    #[test]
    fn provider_hosts() {
        assert!(provider_url("https://cdn.ggntw.com/example").is_ok());
        assert!(provider_url("https://127.0.0.1/example").is_err());
        assert!(provider_url("https://cdn.ggntw.com.evil.example/x").is_err());
    }
}
