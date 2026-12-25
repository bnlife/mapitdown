// 应用共享状态：配置、数据目录、瓦片管线。
// 集中处理 Mutex 锁与持久化，命令层不直接碰锁。

use crate::config::{self, AppConfig};
use crate::error::{AppError, Result};
use crate::tile::TilePipeline;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct AppState {
    cfg: Mutex<AppConfig>,
    pub data_dir: PathBuf,
    pub tiles: TilePipeline,
    /// 任务文件与索引的读改写串行化（自动保存与切换可能并发）。
    pub tasks_lock: Mutex<()>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)?;
        let cfg = config::load_or_init(&data_dir)?;
        let tiles = TilePipeline::new(data_dir.clone());
        Ok(AppState {
            cfg: Mutex::new(cfg),
            data_dir,
            tiles,
            tasks_lock: Mutex::new(()),
        })
    }

    pub fn config(&self) -> AppConfig {
        self.cfg
            .lock()
            .map_err(|e| AppError::Lock(e.to_string()))
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// 在锁内修改配置，返回修改后的快照。
    pub fn with_config<F>(&self, f: F) -> Result<AppConfig>
    where
        F: FnOnce(&mut AppConfig) -> Result<AppConfig>,
    {
        let mut guard = self.cfg.lock().map_err(|e| AppError::Lock(e.to_string()))?;
        f(&mut guard)
    }

    /// 持久化配置并同步回内存。
    pub fn persist(&self, cfg: &AppConfig) -> Result<()> {
        config::save(&self.data_dir, cfg)?;
        let mut guard = self.cfg.lock().map_err(|e| AppError::Lock(e.to_string()))?;
        *guard = cfg.clone();
        Ok(())
    }
}
