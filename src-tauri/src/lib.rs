mod tile;
use tauri::Emitter;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("你好, {}! 这是地图工作台。", name)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![greet])
        .setup(|app| {
            let app_handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let port = tile::start_tile_server().await;
                let _ = app_handle.emit("tile-server-ready", port);
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
