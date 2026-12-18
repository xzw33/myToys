use crate::error::ApiError;
use crate::state::AppState;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::{DialogExt, FilePath};
use tauri_plugin_opener::OpenerExt;

fn file_path_to_string(p: Option<FilePath>) -> Option<String> {
    p.and_then(|fp| fp.simplified().into_path().ok())
        .map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn pick_executable(app: AppHandle) -> Result<Option<String>, ApiError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("选择可执行文件")
        .add_filter("可执行文件与快捷方式", &["exe", "bat", "cmd", "com", "lnk"])
        .add_filter("所有文件", &["*"])
        .pick_file(move |p| {
            let _ = tx.send(file_path_to_string(p));
        });
    rx.await.map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "对话框已关闭", e))
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>, ApiError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("选择文件夹")
        .pick_folder(move |p| {
            let _ = tx.send(file_path_to_string(p));
        });
    rx.await.map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "对话框已关闭", e))
}

#[tauri::command]
pub async fn pick_save_file(app: AppHandle, default_name: String) -> Result<Option<String>, ApiError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("选择保存位置")
        .add_filter("JSON 配置", &["json"])
        .set_file_name(default_name)
        .save_file(move |p| {
            let _ = tx.send(file_path_to_string(p));
        });
    rx.await.map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "对话框已关闭", e))
}

#[tauri::command]
pub async fn pick_import_file(app: AppHandle) -> Result<Option<String>, ApiError> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("选择要导入的配置文件")
        .add_filter("JSON 配置", &["json"])
        .pick_file(move |p| {
            let _ = tx.send(file_path_to_string(p));
        });
    rx.await.map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "对话框已关闭", e))
}

fn open_dir(app: &AppHandle, dir: &std::path::Path) -> Result<(), ApiError> {
    std::fs::create_dir_all(dir)
        .map_err(|e| ApiError::with_source("CONFIG_WRITE_FAILED", "无法创建目录", e))?;
    app.opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| ApiError::with_source("LAUNCH_FAILED", "无法打开目录", e))
}

#[tauri::command]
pub fn open_config_dir(app: AppHandle, state: State<'_, AppState>) -> Result<(), ApiError> {
    let dir = state.config_dir().to_path_buf();
    open_dir(&app, &dir)
}

#[tauri::command]
pub fn open_log_dir(app: AppHandle, state: State<'_, AppState>) -> Result<(), ApiError> {
    let dir = state.log_dir().to_path_buf();
    open_dir(&app, &dir)
}
