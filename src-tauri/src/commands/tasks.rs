// 任务命令：薄控制器，读写与索引逻辑都在 tasks 领域模块。

use crate::error::{AppError, Result};
use crate::state::AppState;
use crate::tasks::{self, TaskList, TaskMeta};
use serde_json::Value;
use tauri::State;

fn lock(state: &AppState) -> Result<std::sync::MutexGuard<'_, ()>> {
    state.tasks_lock.lock().map_err(|e| AppError::Lock(e.to_string()))
}

#[tauri::command]
pub fn list_tasks(state: State<'_, AppState>) -> Result<TaskList> {
    let _g = lock(state.inner())?;
    tasks::list_tasks(&state.data_dir)
}

#[tauri::command]
pub fn load_task(id: String, state: State<'_, AppState>) -> Result<Value> {
    let _g = lock(state.inner())?;
    tasks::load_task(&state.data_dir, &id)
}

#[tauri::command]
pub fn save_task(id: String, project: Value, state: State<'_, AppState>) -> Result<TaskMeta> {
    let _g = lock(state.inner())?;
    tasks::save_task(&state.data_dir, &id, &project)
}

/// 新建任务；`project` 为「打开工程文件导入为新任务」时的现成工程。
#[tauri::command]
pub fn create_task(
    name: Option<String>,
    project: Option<Value>,
    state: State<'_, AppState>,
) -> Result<TaskMeta> {
    let _g = lock(state.inner())?;
    tasks::create_task(&state.data_dir, name, project)
}

#[tauri::command]
pub fn rename_task(id: String, name: String, state: State<'_, AppState>) -> Result<TaskMeta> {
    let _g = lock(state.inner())?;
    tasks::rename_task(&state.data_dir, &id, &name)
}

#[tauri::command]
pub fn delete_task(id: String, state: State<'_, AppState>) -> Result<TaskList> {
    let _g = lock(state.inner())?;
    tasks::delete_task(&state.data_dir, &id)
}

#[tauri::command]
pub fn set_last_task(id: String, state: State<'_, AppState>) -> Result<()> {
    let _g = lock(state.inner())?;
    tasks::set_last_task(&state.data_dir, &id)
}
