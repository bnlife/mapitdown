// lib.rs — Tauri Builder + 命令注册（阶段2）
// 阶段2新增：mod tile / mod config，get_tile / get_tile_source / set_tile_source 命令
// 缓存和配置统一放在 app_data_dir（Windows: AppData\Roaming\com.mapitdown.app\）

mod config;
mod models;
mod geom;
mod tile;
mod sources;

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;
use tauri::State;

/// 应用共享状态。
struct AppState {
    cfg: Mutex<config::AppConfig>,
    data_dir: PathBuf,
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("你好, {}! 这是地图工作台。", name)
}

/// 前端拿瓦片字节。空 Vec = 拿不到。
#[tauri::command]
async fn get_tile(
    z: u32,
    x: u32,
    y: u32,
    state: State<'_, AppState>,
) -> Result<Vec<u8>, String> {
    let (source, data_dir) = {
        let guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
        (guard.tile_source.clone(), state.data_dir.clone())
    };
    let data = tile::fetch_tile(z, x, y, &source, &data_dir).await;
    Ok(data)
}

/// 取当前图源 URL 模板。
#[tauri::command]
fn get_tile_source(state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
    Ok(guard.tile_source.clone())
}

/// 设置当前图源 URL 模板，并持久化。
#[tauri::command]
fn set_tile_source(url: String, state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
        guard.tile_source = url.clone();
    }
    let data_dir = state.data_dir.clone();
    let cfg_snapshot = {
        let guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
        guard.clone()
    };
    config::save(&data_dir, &cfg_snapshot).map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // 获取 app_data_dir，确保存在
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("无法获取 app_data_dir");
            std::fs::create_dir_all(&data_dir)
                .expect("无法创建 app_data_dir");
            println!("[lib] app_data_dir: {}", data_dir.display());

            // 加载配置
            let cfg = config::load_or_init(&data_dir);
            println!("[lib] 当前图源: {}", cfg.tile_source);

            // 存入 managed state
            app.manage(AppState {
                cfg: Mutex::new(cfg),
                data_dir,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            get_tile,
            get_tile_source,
            set_tile_source
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
