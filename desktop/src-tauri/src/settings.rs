use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub language: String,
    pub mode: String,
    pub download_dir: PathBuf,
    pub engine_dir: Option<PathBuf>,
    pub download_confirmed: bool,
    pub install_confirmed: bool,
    pub reduced_transparency: bool,
}
impl Settings {
    pub fn load(data: &Path, downloads: PathBuf) -> Self {
        let mut result: Self = fs::read(data.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_slice(&s).ok())
            .unwrap_or(Self {
                language: "vi".into(),
                mode: "install".into(),
                download_dir: downloads,
                engine_dir: None,
                download_confirmed: false,
                install_confirmed: false,
                reduced_transparency: false,
            });
        if !["vi", "en"].contains(&result.language.as_str()) {
            result.language = "vi".into()
        }
        if !["install", "download"].contains(&result.mode.as_str()) {
            result.mode = "install".into()
        }
        if result
            .engine_dir
            .as_ref()
            .map(|p| !p.is_dir())
            .unwrap_or(true)
        {
            result.engine_dir = None;
            result.install_confirmed = false
        }
        result
    }
    pub fn save(&self, data: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| "Không lưu được thiết lập.")?;
        let tmp = data.join("settings.json.tmp");
        fs::write(&tmp, bytes).map_err(|_| "Không lưu được thiết lập.")?;
        fs::rename(tmp, data.join("settings.json")).map_err(|_| "Không lưu được thiết lập.".into())
    }
    pub fn destination(&self) -> Result<PathBuf, String> {
        if self.mode == "install" {
            if !self.install_confirmed {
                return Err("Chọn hoặc xác nhận thư mục Wallpaper Engine trước khi tải.".into());
            }
            self.engine_dir
                .clone()
                .ok_or("Chưa chọn thư mục Wallpaper Engine.".into())
        } else {
            if !self.download_confirmed {
                return Err("Chọn hoặc xác nhận thư mục tải về trước khi tải.".into());
            }
            Ok(self.download_dir.clone())
        }
    }
}
fn add_candidate(list: &mut Vec<PathBuf>, path: PathBuf) {
    if path.is_dir()
        && !list.iter().any(|p| {
            p.to_string_lossy()
                .eq_ignore_ascii_case(&path.to_string_lossy())
        })
    {
        list.push(path)
    }
}
fn engine_root(list: &mut Vec<PathBuf>, root: &Path) {
    for part in ["projects/myprojects", "projects/backup"] {
        add_candidate(list, root.join(part));
    }
}
pub fn discover(saved: Option<&Path>) -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Some(path) = saved {
        add_candidate(&mut list, path.into())
    }
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(p) = std::env::var_os(key) {
            let steam = PathBuf::from(p).join("Steam");
            engine_root(&mut list, &steam.join("steamapps/common/wallpaper_engine"));
            steam_libraries(&mut list, &steam)
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let script="[Console]::OutputEncoding=[Text.UTF8Encoding]::new(); $p=@(); $s=(Get-ItemProperty 'HKCU:\\Software\\Valve\\Steam' -ErrorAction SilentlyContinue).SteamPath; if($s){$p+=$s}; Get-Process wallpaper64,wallpaper32,wallpaper_engine -ErrorAction SilentlyContinue | ForEach-Object {try{if($_.Path){$p+=$_.Path}}catch{}}; $p | ConvertTo-Json -Compress";
        if let Ok(out) = Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .creation_flags(0x08000000)
            .output()
        {
            if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                let paths = if let Some(s) = value.as_str() {
                    vec![s.to_owned()]
                } else {
                    value
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|p| p.as_str().map(str::to_owned))
                                .collect()
                        })
                        .unwrap_or_default()
                };
                for p in paths {
                    let path = PathBuf::from(p);
                    if path.is_file() {
                        if let Some(root) = path.parent() {
                            engine_root(&mut list, root)
                        }
                    } else {
                        engine_root(&mut list, &path.join("steamapps/common/wallpaper_engine"));
                        steam_libraries(&mut list, &path)
                    }
                }
            }
        }
    }
    // Portable installs are often one directory below a drive root. Never crawl entire disks.
    for drive in ["C:\\", "D:\\", "E:\\", "F:\\"] {
        if let Ok(entries) = fs::read_dir(drive) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_lowercase();
                if name.contains("wallpaper")
                    && e.file_type()
                        .map(|t| t.is_dir() && !t.is_symlink())
                        .unwrap_or(false)
                {
                    engine_root(&mut list, &e.path())
                }
                if name == "steamlibrary" {
                    engine_root(
                        &mut list,
                        &e.path().join("steamapps/common/wallpaper_engine"),
                    );
                    steam_libraries(&mut list, &e.path())
                }
            }
        }
    }
    list
}
fn steam_libraries(list: &mut Vec<PathBuf>, steam: &Path) {
    if let Ok(vdf) = fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")) {
        for line in vdf.lines() {
            let values: Vec<_> = line.split('"').collect();
            if values.get(1) == Some(&"path") {
                if let Some(path) = values.get(3) {
                    let root = PathBuf::from(path.replace("\\\\", "\\"));
                    engine_root(list, &root.join("steamapps/common/wallpaper_engine"))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destinations_require_separate_confirmation_and_persist() {
        let root = std::env::temp_dir().join(format!("walldrop-settings-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("engine")).unwrap();
        let mut s = Settings::load(&root, root.join("downloads"));
        assert!(s.destination().is_err());
        s.engine_dir = Some(root.join("engine"));
        s.install_confirmed = true;
        assert_eq!(s.destination().unwrap(), root.join("engine"));
        s.mode = "download".into();
        assert!(s.destination().is_err());
        s.download_confirmed = true;
        s.language = "en".into();
        s.save(&root).unwrap();
        s.save(&root).unwrap();
        let restored = Settings::load(&root, root.join("unused"));
        assert_eq!(restored.language, "en");
        assert_eq!(restored.destination().unwrap(), root.join("downloads"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "Checks this machine's installation without writing to it"]
    fn detects_local_engine() {
        let expected = PathBuf::from(std::env::var("WALLDROP_EXPECTED_ENGINE").unwrap());
        let found = discover(None);
        assert!(found.iter().any(|p| p == &expected), "Detected: {found:?}");
        println!("Detected expected Wallpaper Engine project directory");
    }
}
