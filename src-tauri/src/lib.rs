// Maploom 后端入口：Tauri Builder、状态初始化、命令注册。

mod commands;
mod config;
mod error;
mod geom;
mod hydro;
mod imports;
mod project;
mod state;
mod tasks;
mod tile;

use tauri::Manager;
use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::Webview),
                ])
                .level(if cfg!(debug_assertions) {
                    log::LevelFilter::Debug
                } else {
                    log::LevelFilter::Info
                })
                .max_file_size(5 * 1024 * 1024)
                .rotation_strategy(RotationStrategy::KeepSome(7))
                .timezone_strategy(TimezoneStrategy::UseLocal)
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_data_dir().expect("无法获取 app_data_dir");
            log::info!("[app] data_dir = {}", data_dir.display());
            let state = state::AppState::new(data_dir).expect("初始化应用状态失败");
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::tiles::list_sources,
            commands::tiles::get_active_source,
            commands::tiles::add_source,
            commands::tiles::remove_source,
            commands::tiles::set_active_source,
            commands::tiles::get_viewport,
            commands::tiles::save_viewport,
            commands::tiles::get_tile,
            commands::tiles::get_cache_stats,
            commands::tiles::clear_tile_cache,
            commands::geom::haversine_distance,
            commands::geom::measure_line,
            commands::geom::measure_polygon,
            commands::geom::measure_bbox,
            commands::geom::bbox_span,
            commands::imports::import_files,
            commands::imports::parse_geojson_text,
            commands::imports::filter_features,
            commands::project::new_project,
            commands::project::save_project,
            commands::project::open_project,
            commands::project::export_geojson,
            commands::project::export_png,
            commands::project::log,
            commands::tasks::list_tasks,
            commands::tasks::load_task,
            commands::tasks::save_task,
            commands::tasks::create_task,
            commands::tasks::rename_task,
            commands::tasks::delete_task,
            commands::tasks::set_last_task,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
