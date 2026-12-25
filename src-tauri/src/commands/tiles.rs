// 图源与瓦片命令：薄控制器，逻辑都在 tile/config 领域模块。

use crate::config::{self, SourceKind, TileSource, Viewport};
use crate::error::{AppError, Result};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn list_sources(state: State<'_, AppState>) -> Result<Vec<TileSource>> {
    Ok(state.config().sources.clone())
}

/// 当前底图（绝不会是叠加层）。
#[tauri::command]
pub fn get_active_source(state: State<'_, AppState>) -> Result<TileSource> {
    config::active_source(&state.config())
}

#[tauri::command]
pub fn add_source(source: TileSource, state: State<'_, AppState>) -> Result<Vec<TileSource>> {
    if source.template.trim().is_empty() || !source.template.contains("{z}") {
        return Err(AppError::Invalid("图源模板必须含 {z} 占位符".into()));
    }
    if source.id.trim().is_empty() || source.id.contains('/') {
        return Err(AppError::Invalid("图源 id 不能为空或含 /".into()));
    }
    let cfg = state.with_config(|c| {
        if c.sources.iter().any(|s| s.id == source.id) {
            return Err(AppError::Invalid("图源 id 已存在".into()));
        }
        c.sources.push(source);
        Ok(c.clone())
    })?;
    state.persist(&cfg)?;
    Ok(cfg.sources)
}

#[tauri::command]
pub fn remove_source(id: String, state: State<'_, AppState>) -> Result<Vec<TileSource>> {
    let cfg = state.with_config(|c| match c.sources.iter().find(|s| s.id == id) {
        Some(s) if s.builtin => Err(AppError::Invalid("内置预设不可删除".into())),
        None => Err(AppError::Invalid("图源不存在".into())),
        _ => {
            let remaining = c
                .sources
                .iter()
                .filter(|s| s.id != id && s.kind == SourceKind::Basemap)
                .count();
            if remaining == 0 {
                return Err(AppError::Invalid("至少保留一个底图".into()));
            }
            c.sources.retain(|s| s.id != id);
            if c.active_source_id == id {
                c.active_source_id = c
                    .sources
                    .iter()
                    .find(|s| s.kind == SourceKind::Basemap)
                    .map(|s| s.id.clone())
                    .unwrap_or_default();
            }
            Ok(c.clone())
        }
    })?;
    state.persist(&cfg)?;
    Ok(cfg.sources)
}

/// 切换当前底图并持久化。叠加层不通过此命令切换。
#[tauri::command]
pub fn set_active_source(id: String, state: State<'_, AppState>) -> Result<TileSource> {
    let cfg = state.with_config(|c| {
        if !c
            .sources
            .iter()
            .any(|s| s.id == id && s.kind == SourceKind::Basemap)
        {
            return Err(AppError::Config("底图不存在或该图源不是底图".into()));
        }
        c.active_source_id = id;
        Ok(c.clone())
    })?;
    state.persist(&cfg)?;
    config::active_source(&cfg)
}

#[tauri::command]
pub fn get_viewport(state: State<'_, AppState>) -> Result<Viewport> {
    Ok(state.config().viewport.clone())
}

#[tauri::command]
pub fn save_viewport(viewport: Viewport, state: State<'_, AppState>) -> Result<()> {
    let cfg = state.with_config(|c| {
        c.viewport = viewport;
        Ok(c.clone())
    })?;
    state.persist(&cfg)
}

/// 取一张瓦片。source_id 指明用哪个图源模板，使同一协议可服务底图与多个叠加层。
/// 空数组表示拿不到，前端按空瓦片处理。
#[tauri::command]
pub async fn get_tile(
    source_id: String,
    z: u32,
    x: u32,
    y: u32,
    state: State<'_, AppState>,
) -> Result<Vec<u8>> {
    let source = config::source_by_id(&state.config(), &source_id)?;
    Ok(state.tiles.fetch(z, x, y, &source).await)
}

/// 缓存占用合计 + 按图源明细（多源并存后不能只看当前底图）。
#[tauri::command]
pub fn get_cache_stats(state: State<'_, AppState>) -> Result<serde_json::Value> {
    let breakdown = crate::tile::cache_breakdown(&state.data_dir);
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut sources = Vec::with_capacity(breakdown.len());
    for (id, b, f) in &breakdown {
        bytes += *b;
        files += *f;
        sources.push(serde_json::json!({ "id": id, "bytes": b, "files": f }));
    }
    Ok(serde_json::json!({ "bytes": bytes, "files": files, "sources": sources }))
}

#[tauri::command]
pub fn clear_tile_cache(state: State<'_, AppState>) -> Result<()> {
    let dir = config::cache_root(&state.data_dir);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
        log::info!("[cache] 已清空 {}", dir.display());
    }
    Ok(())
}
