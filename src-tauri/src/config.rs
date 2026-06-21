// config.rs — JSON 配置仓库（阶段2+6）
// 职责：读写 config.json，存当前图源 URL 模板 + 图层样式覆盖。
//
// config.json 放在 Tauri app_data_dir（Windows: AppData\Roaming\com.mapitdown.app\）。
// 首次读不到则用默认 ArcGIS。路径由 lib.rs 在启动时传入。
// 结构：{ "tile_source": "...", "layer_styles": { "ne:coastline": {...} } }

use crate::style::LayerStyle;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// ArcGIS 地形阴影（与阶段1直连源站一致），作为默认图源。
pub const DEFAULT_TILE_SOURCE: &str =
    "https://server.arcgisonline.com/ArcGIS/rest/services/World_Shaded_Relief/MapServer/tile/{z}/{y}/{x}";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct AppConfig {
    pub tile_source: String,
    #[serde(default)]
    pub layer_styles: HashMap<String, LayerStyle>,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            tile_source: DEFAULT_TILE_SOURCE.to_string(),
            layer_styles: HashMap::new(),
        }
    }
}

/// 获取缓存目录路径（app_data_dir/cache/tiles/）。
pub fn cache_tiles_dir(data_dir: &PathBuf) -> PathBuf {
    data_dir.join("cache").join("tiles")
}

/// 获取缓存中单张瓦片的完整路径。
pub fn tile_cache_path(data_dir: &PathBuf, z: u32, x: u32, y: u32) -> PathBuf {
    cache_tiles_dir(data_dir)
        .join(z.to_string())
        .join(x.to_string())
        .join(format!("{}.jpg", y))
}

fn config_path(data_dir: &PathBuf) -> PathBuf {
    data_dir.join("config.json")
}

/// 读配置。读不到或解析失败 → 返回默认，并落盘写一份（保证后续稳定）。
pub fn load_or_init(data_dir: &PathBuf) -> AppConfig {
    let path = config_path(data_dir);
    log::debug!("[config] 配置路径: {}", path.display());

    match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<AppConfig>(&text) {
            Ok(cfg) => cfg,
            Err(e) => {
                log::warn!("[config] 配置解析失败，用默认（配置文件可能已损坏）: {}", e);
                let def = AppConfig::default();
                let _ = save(data_dir, &def);
                def
            }
        },
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                log::info!("[config] 配置不存在，初始化默认（ArcGIS）");
            } else {
                log::warn!("[config] 配置读取失败，用默认: {}", e);
            }
            let def = AppConfig::default();
            let _ = save(data_dir, &def);
            def
        }
    }
}

/// 写配置。
pub fn save(data_dir: &PathBuf, cfg: &AppConfig) -> std::io::Result<()> {
    let path = config_path(data_dir);
    // 确保目录存在
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(cfg).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(&path, text)?;
    log::info!("[config] 已保存到 {}: tile_source={}", path.display(), cfg.tile_source);
    Ok(())
}
