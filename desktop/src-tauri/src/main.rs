#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod library;
mod settings;
use library::Library;
use serde_json::{json, Value};
use tauri::Manager;

#[tauri::command]
async fn call_api(
    path: String,
    body: Option<Value>,
    state: tauri::State<'_, Library>,
) -> Result<Value, String> {
    let data = body.unwrap_or(Value::Null);
    if path == "/api/settings" {
        return state.preferences(if data.is_null() { None } else { Some(data) });
    }
    if path == "/api/detect" {
        let lib = state.inner().clone();
        return tauri::async_runtime::spawn_blocking(move || lib.detect())
            .await
            .map_err(|_| "Không dò được thư mục.".to_string());
    }
    if path == "/api/choose-folder" {
        let lib = state.inner().clone();
        let current = lib.current_destination();
        let title = if lib.language() == "en" {
            "Choose wallpaper folder"
        } else {
            "Chọn thư mục lưu wallpaper"
        };
        return tauri::async_runtime::spawn_blocking(move || {
            let dialog = rfd::FileDialog::new()
                .set_title(title)
                .set_directory(current);
            if let Some(folder) = dialog.pick_folder() {
                lib.choose_folder(folder)?;
            }
            lib.preferences(None)
        })
        .await
        .map_err(|_| "Không mở được hộp thoại chọn thư mục.".to_string())?;
    }
    if path == "/api/use-detected" {
        state.confirm_destination(data["folder"].as_str())?;
        return state.preferences(None);
    }
    if path == "/api/jobs" {
        return if data.is_null() {
            Ok(json!({"jobs":state.jobs()}))
        } else {
            Ok(json!({"job":state.add(data["link"].as_str().unwrap_or(""))?}))
        };
    }
    if path == "/api/open-link" {
        state.open_link(data["url"].as_str().unwrap_or(""))?;
        return Ok(json!({"opened":true}));
    }
    let parts: Vec<_> = path.trim_matches('/').split('/').collect();
    if parts.len() != 4 || parts[0] != "api" || parts[1] != "jobs" {
        return Err("Không tìm thấy thao tác.".into());
    }
    let id = parts[2];
    match parts[3] {
        "cancel" => Ok(json!({"job":state.cancel(id)?})),
        "dismiss" => {
            state.dismiss(id)?;
            Ok(json!({"removed":true}))
        }
        "folder" => {
            state.open_folder(id)?;
            Ok(json!({"opened":true}))
        }
        "save" => {
            let source = state.zip_path(id)?;
            let english = state.language() == "en";
            let saved = tauri::async_runtime::spawn_blocking(move || -> Result<bool, String> {
                let file = source
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                if let Some(target) = rfd::FileDialog::new()
                    .set_title(if english {
                        "Save wallpaper package"
                    } else {
                        "Lưu bộ wallpaper"
                    })
                    .set_file_name(file)
                    .add_filter("ZIP", &["zip"])
                    .save_file()
                {
                    if target != source {
                        std::fs::copy(source, target)
                            .map_err(|_| "Không lưu được ZIP tại vị trí đã chọn.".to_string())?;
                    }
                    return Ok(true);
                }
                Ok(false)
            })
            .await
            .map_err(|_| "Không mở được hộp thoại lưu tệp.".to_string())??;
            Ok(json!({"saved":saved}))
        }
        _ => Err("Thao tác không được hỗ trợ.".into()),
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let metadata = app.path().app_local_data_dir()?.join("state");
            let downloads = app.path().download_dir()?.join("WallDrop");
            app.manage(Library::new(metadata, downloads).map_err(std::io::Error::other)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call_api])
        .run(tauri::generate_context!())
        .expect("Không khởi động được WallDrop");
}
