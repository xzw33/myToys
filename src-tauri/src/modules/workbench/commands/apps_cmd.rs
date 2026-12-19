use crate::error::ApiError;
use crate::modules::workbench::apps::{self, AppChoice};
use crate::modules::workbench::icons;

#[tauri::command]
pub async fn list_installed_apps() -> Result<Vec<AppChoice>, ApiError> {
    tokio::task::spawn_blocking(apps::list_installed_apps)
        .await
        .map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "扫描已安装应用失败", e))
}

#[tauri::command]
pub async fn list_active_desktop_apps() -> Result<Vec<AppChoice>, ApiError> {
    tokio::task::spawn_blocking(apps::list_active_desktop_apps)
        .await
        .map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "扫描桌面运行应用失败", e))
}

/// 获取应用图标（PNG data URL），后端带缓存
#[tauri::command]
pub async fn get_app_icon(path: String) -> Result<Option<String>, ApiError> {
    tokio::task::spawn_blocking(move || icons::get_app_icon(&path))
        .await
        .map_err(|e| ApiError::with_source("INVALID_ARGUMENT", "读取应用图标失败", e))
}
