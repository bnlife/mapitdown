// 工程文件命令。

use crate::error::Result;
use crate::project;

#[tauri::command]
pub fn new_project() -> serde_json::Value {
    project::new_project()
}

#[tauri::command]
pub fn save_project(path: String, project: serde_json::Value) -> Result<()> {
    project::save_project(&path, &project)
}

#[tauri::command]
pub fn open_project(path: String) -> Result<serde_json::Value> {
    project::open_project(&path)
}

/// 导出：把要素集合写成 GeoJSON 文件。
#[tauri::command]
pub fn export_geojson(path: String, collection: serde_json::Value) -> Result<()> {
    project::save_geojson(&path, &collection)
}

/// 导出：把前端生成的 PNG data URL 落盘。
#[tauri::command]
pub fn export_png(path: String, data_url: String) -> Result<()> {
    project::save_png_data_url(&path, &data_url)
}

/// 前端日志转发到 Rust 日志（沿用 talkie 的做法）。
#[tauri::command]
pub fn log(level: String, message: String) {
    match level.as_str() {
        "error" => log::error!("FE | {}", message),
        "warn" => log::warn!("FE | {}", message),
        "debug" => log::debug!("FE | {}", message),
        _ => log::info!("FE | {}", message),
    }
}
