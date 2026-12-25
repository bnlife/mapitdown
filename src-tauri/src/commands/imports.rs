// 批量导入命令。

use crate::error::Result;
use crate::imports::{self, ImportResult};

#[tauri::command]
pub fn import_files(paths: Vec<String>) -> Vec<ImportResult> {
    log::info!("[import] 批量导入 {} 个文件", paths.len());
    imports::import_batch(&paths)
}

#[tauri::command]
pub fn parse_geojson_text(text: String) -> Result<serde_json::Value> {
    imports::normalize_geojson(&text)
}

#[tauri::command]
pub fn filter_features(bbox: Vec<f64>, collection: serde_json::Value) -> Result<serde_json::Value> {
    if bbox.len() != 4 {
        return Err(crate::error::AppError::Invalid("bbox 必须是 4 个元素".into()));
    }
    Ok(imports::filter_by_bbox(
        &collection,
        [bbox[0], bbox[1], bbox[2], bbox[3]],
    ))
}
