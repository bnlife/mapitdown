// 任务存储：每个任务一个 `maploom.project/2` JSON 文件，外加 `index.json` 列表索引。
// 任务文件就是工程文件，因此「另存为/打开 .maploom.json」与任务保存共用同一格式。
// 自动保存由前端防抖驱动，这里只提供原子的读写与索引维护。

use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TASKS_INDEX_SCHEMA: &str = "maploom.tasks/1";

fn default_index_schema() -> String {
    TASKS_INDEX_SCHEMA.into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskMeta {
    pub id: String,
    pub name: String,
    /// 毫秒时间戳（UTC），前端转相对时间。
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub basemap_id: String,
    #[serde(default)]
    pub layer_count: u32,
    #[serde(default)]
    pub feature_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskIndex {
    #[serde(default = "default_index_schema")]
    pub schema: String,
    #[serde(default)]
    pub last_task_id: String,
    #[serde(default)]
    pub tasks: Vec<TaskMeta>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TaskList {
    pub schema: String,
    pub last_task_id: String,
    pub tasks: Vec<TaskMeta>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn tasks_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("tasks")
}

fn index_path(data_dir: &Path) -> PathBuf {
    tasks_dir(data_dir).join("index.json")
}

/// 校验任务 id（`task-<uuid>`），拒绝任何路径分隔符与 `..`。
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn task_path(data_dir: &Path, id: &str) -> Result<PathBuf> {
    if !valid_id(id) {
        return Err(AppError::Invalid(format!("任务 id 无效: {id}")));
    }
    Ok(tasks_dir(data_dir).join(format!("{id}.json")))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // 临时文件名带随机后缀，避免并发写同一路径时互相踩到。
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    std::fs::write(&tmp, bytes)?;
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

/// 从工程 JSON 里提取索引展示用的摘要信息。
fn summarize(project: &Value) -> (String, String, u32, u32) {
    let name = project
        .get("name")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("未命名地图")
        .to_string();
    let basemap = project
        .get("basemap_id")
        .and_then(|v| v.as_str())
        .unwrap_or("default")
        .to_string();
    let layers = project.get("layers").and_then(|v| v.as_array());
    let layer_count = layers.map(|l| l.len() as u32).unwrap_or(0);
    let feature_count = layers
        .map(|list| {
            list.iter()
                .map(|l| {
                    l.get("collection")
                        .and_then(|c| c.get("features"))
                        .and_then(|f| f.as_array())
                        .map(|a| a.len() as u32)
                        .unwrap_or(0)
                })
                .sum()
        })
        .unwrap_or(0);
    (name, basemap, layer_count, feature_count)
}

fn empty_index() -> TaskIndex {
    TaskIndex {
        schema: TASKS_INDEX_SCHEMA.into(),
        last_task_id: String::new(),
        tasks: vec![],
    }
}

fn read_index(data_dir: &Path) -> TaskIndex {
    match std::fs::read_to_string(index_path(data_dir)) {
        Ok(text) => match serde_json::from_str::<TaskIndex>(&text) {
            Ok(mut idx) => {
                idx.schema = TASKS_INDEX_SCHEMA.into();
                idx
            }
            Err(e) => {
                log::warn!("[tasks] 索引解析失败，按目录重建: {}", e);
                empty_index()
            }
        },
        Err(_) => empty_index(),
    }
}

fn write_index(data_dir: &Path, idx: &TaskIndex) -> Result<()> {
    let text = serde_json::to_string_pretty(idx).map_err(|e| AppError::Parse(e.to_string()))?;
    atomic_write(&index_path(data_dir), text.as_bytes())
}

fn meta_from_file(data_dir: &Path, id: &str, mtime_ms: u64) -> Option<TaskMeta> {
    let path = task_path(data_dir, id).ok()?;
    let text = std::fs::read_to_string(&path).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let (name, basemap_id, layer_count, feature_count) = summarize(&v);
    Some(TaskMeta {
        id: id.into(),
        name,
        created_at: mtime_ms,
        updated_at: mtime_ms,
        basemap_id,
        layer_count,
        feature_count,
    })
}

/// 以磁盘文件为准校正索引：删掉已不存在的条目，把新出现的任务文件补进来。
/// 返回是否发生了修正（需要回写 index.json）。
fn reconcile(data_dir: &Path, idx: &mut TaskIndex) -> bool {
    let dir = tasks_dir(data_dir);
    let mut files: HashMap<String, u64> = HashMap::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name == "index.json" || !name.ends_with(".json") {
                continue;
            }
            let id = name.trim_end_matches(".json").to_string();
            if !valid_id(&id) {
                continue;
            }
            let mtime = e
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0);
            files.insert(id, mtime);
        }
    }

    let mut changed = false;
    let before = idx.tasks.len();
    idx.tasks.retain(|t| files.contains_key(&t.id));
    if idx.tasks.len() != before {
        changed = true;
    }
    let known: HashSet<String> = idx.tasks.iter().map(|t| t.id.clone()).collect();
    let mut missing: Vec<(String, u64)> = files
        .into_iter()
        .filter(|(id, _)| !known.contains(id))
        .collect();
    missing.sort_by(|a, b| a.0.cmp(&b.0));
    for (id, mtime) in missing {
        if let Some(meta) = meta_from_file(data_dir, &id, mtime) {
            idx.tasks.push(meta);
            changed = true;
        }
    }
    if !idx.last_task_id.is_empty() && !idx.tasks.iter().any(|t| t.id == idx.last_task_id) {
        idx.last_task_id.clear();
        changed = true;
    }
    changed
}

fn sorted(list: &TaskIndex) -> TaskList {
    let mut tasks = list.tasks.clone();
    tasks.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then_with(|| a.id.cmp(&b.id)));
    TaskList {
        schema: TASKS_INDEX_SCHEMA.into(),
        last_task_id: list.last_task_id.clone(),
        tasks,
    }
}

pub fn list_tasks(data_dir: &Path) -> Result<TaskList> {
    let mut idx = read_index(data_dir);
    if reconcile(data_dir, &mut idx) {
        write_index(data_dir, &idx)?;
    }
    Ok(sorted(&idx))
}

pub fn load_task(data_dir: &Path, id: &str) -> Result<Value> {
    let path = task_path(data_dir, id)?;
    let text = std::fs::read_to_string(&path)?;
    serde_json::from_str(&text).map_err(|e| AppError::Parse(format!("任务文件不是合法 JSON: {e}")))
}

pub fn save_task(data_dir: &Path, id: &str, project: &Value) -> Result<TaskMeta> {
    let path = task_path(data_dir, id)?;
    crate::project::validate_project(project)?;
    let text = serde_json::to_string_pretty(project).map_err(|e| AppError::Parse(e.to_string()))?;
    atomic_write(&path, text.as_bytes())?;

    let (name, basemap_id, layer_count, feature_count) = summarize(project);
    let mut idx = read_index(data_dir);
    reconcile(data_dir, &mut idx);
    let now = now_ms();
    let meta = if let Some(t) = idx.tasks.iter_mut().find(|t| t.id == id) {
        t.name = name;
        t.basemap_id = basemap_id;
        t.layer_count = layer_count;
        t.feature_count = feature_count;
        t.updated_at = now;
        t.clone()
    } else {
        let t = TaskMeta {
            id: id.into(),
            name,
            created_at: now,
            updated_at: now,
            basemap_id,
            layer_count,
            feature_count,
        };
        idx.tasks.push(t.clone());
        t
    };
    if idx.last_task_id.is_empty() {
        idx.last_task_id = id.into();
    }
    write_index(data_dir, &idx)?;
    log::debug!("[tasks] 已保存任务 {} ({})", id, meta.name);
    Ok(meta)
}

pub fn create_task(
    data_dir: &Path,
    name: Option<String>,
    project: Option<Value>,
) -> Result<TaskMeta> {
    let mut idx = read_index(data_dir);
    reconcile(data_dir, &mut idx);
    let id = format!("task-{}", uuid::Uuid::new_v4());
    let wanted = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());

    let mut value = project.unwrap_or_else(crate::project::new_project);
    {
        let obj = value
            .as_object_mut()
            .ok_or_else(|| AppError::Invalid("工程内容必须是对象".into()))?;
        if let Some(n) = wanted {
            obj.insert("name".into(), Value::String(n));
        } else if !obj
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| !s.is_empty())
            .unwrap_or(false)
        {
            obj.insert("name".into(), Value::String("未命名地图".into()));
        }
    }
    crate::project::validate_project(&value)?;
    let text = serde_json::to_string_pretty(&value).map_err(|e| AppError::Parse(e.to_string()))?;
    atomic_write(&task_path(data_dir, &id)?, text.as_bytes())?;

    let (name, basemap_id, layer_count, feature_count) = summarize(&value);
    let now = now_ms();
    let meta = TaskMeta {
        id: id.clone(),
        name,
        created_at: now,
        updated_at: now,
        basemap_id,
        layer_count,
        feature_count,
    };
    idx.tasks.push(meta.clone());
    idx.last_task_id = id;
    write_index(data_dir, &idx)?;
    log::info!("[tasks] 新建任务 {} ({})", meta.id, meta.name);
    Ok(meta)
}

pub fn rename_task(data_dir: &Path, id: &str, name: &str) -> Result<TaskMeta> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Invalid("任务名称不能为空".into()));
    }
    let path = task_path(data_dir, id)?;
    let mut idx = read_index(data_dir);
    reconcile(data_dir, &mut idx);
    let meta = {
        let entry = idx
            .tasks
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or_else(|| AppError::Invalid("任务不存在".into()))?;
        entry.name = name.to_string();
        entry.updated_at = now_ms();
        entry.clone()
    };
    // 同步任务文件里的 name 字段，保证索引与文件一致。
    if let Ok(text) = std::fs::read_to_string(&path) {
        if let Ok(mut v) = serde_json::from_str::<Value>(&text) {
            if let Some(o) = v.as_object_mut() {
                o.insert("name".into(), Value::String(name.to_string()));
            }
            if let Ok(t) = serde_json::to_string_pretty(&v) {
                atomic_write(&path, t.as_bytes())?;
            }
        }
    }
    write_index(data_dir, &idx)?;
    Ok(meta)
}

pub fn delete_task(data_dir: &Path, id: &str) -> Result<TaskList> {
    let path = task_path(data_dir, id)?;
    let mut idx = read_index(data_dir);
    reconcile(data_dir, &mut idx);
    if path.exists() {
        std::fs::remove_file(&path)?;
    }
    idx.tasks.retain(|t| t.id != id);
    if idx.last_task_id == id {
        idx.last_task_id.clear();
    }
    write_index(data_dir, &idx)?;
    log::info!("[tasks] 已删除任务 {}", id);
    Ok(sorted(&idx))
}

pub fn set_last_task(data_dir: &Path, id: &str) -> Result<()> {
    let mut idx = read_index(data_dir);
    reconcile(data_dir, &mut idx);
    if !id.is_empty() && !idx.tasks.iter().any(|t| t.id == id) {
        return Err(AppError::Invalid("任务不存在".into()));
    }
    if idx.last_task_id != id {
        idx.last_task_id = id.to_string();
        write_index(data_dir, &idx)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maploom-tasks-{tag}-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn project_with(name: &str, features: usize) -> Value {
        let mut p = crate::project::new_project();
        let obj = p.as_object_mut().unwrap();
        obj.insert("name".into(), Value::String(name.into()));
        obj.insert("basemap_id".into(), Value::String("esri-imagery".into()));
        obj.insert(
            "layers".into(),
            serde_json::json!([{
                "id": "layer-1",
                "name": "测试图层",
                "visible": true,
                "kinds": ["Point"],
                "styles": {},
                "collection": {
                    "type": "FeatureCollection",
                    "features": (0..features)
                        .map(|i| serde_json::json!({
                            "type": "Feature",
                            "geometry": {"type": "Point", "coordinates": [116.0 + i as f64, 39.0]},
                            "properties": {}
                        }))
                        .collect::<Vec<_>>()
                }
            }]),
        );
        p
    }

    #[test]
    fn create_list_load_save_roundtrip() {
        let dir = temp_dir("roundtrip");
        let meta = create_task(&dir, Some("第一张".into()), Some(project_with("第一张", 2))).unwrap();
        assert!(meta.id.starts_with("task-"));
        assert_eq!(meta.name, "第一张");
        assert_eq!(meta.layer_count, 1);
        assert_eq!(meta.feature_count, 2);

        let list = list_tasks(&dir).unwrap();
        assert_eq!(list.tasks.len(), 1);
        assert_eq!(list.last_task_id, meta.id);

        let loaded = load_task(&dir, &meta.id).unwrap();
        assert_eq!(loaded["name"], "第一张");
        assert_eq!(loaded["layers"][0]["collection"]["features"].as_array().unwrap().len(), 2);

        // 保存后再读：名称/统计同步
        let updated = save_task(&dir, &meta.id, &project_with("改名后的图", 3)).unwrap();
        assert_eq!(updated.name, "改名后的图");
        assert_eq!(updated.feature_count, 3);
        let loaded = load_task(&dir, &meta.id).unwrap();
        assert_eq!(loaded["name"], "改名后的图");
        assert_eq!(list_tasks(&dir).unwrap().tasks[0].feature_count, 3);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn create_defaults_to_unnamed_map() {
        let dir = temp_dir("default");
        let meta = create_task(&dir, None, None).unwrap();
        assert_eq!(meta.name, "未命名地图");
        assert_eq!(meta.layer_count, 0);
        let loaded = load_task(&dir, &meta.id).unwrap();
        assert_eq!(loaded["schema"], "maploom.project/2");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rename_syncs_index_and_file() {
        let dir = temp_dir("rename");
        let meta = create_task(&dir, Some("旧名".into()), None).unwrap();
        let renamed = rename_task(&dir, &meta.id, "新名").unwrap();
        assert_eq!(renamed.name, "新名");
        let loaded = load_task(&dir, &meta.id).unwrap();
        assert_eq!(loaded["name"], "新名");
        assert!(rename_task(&dir, &meta.id, "   ").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn delete_removes_file_and_clears_last() {
        let dir = temp_dir("delete");
        let a = create_task(&dir, Some("A".into()), None).unwrap();
        let b = create_task(&dir, Some("B".into()), None).unwrap();
        assert_eq!(list_tasks(&dir).unwrap().last_task_id, b.id);
        let left = delete_task(&dir, &b.id).unwrap();
        assert_eq!(left.tasks.len(), 1);
        assert_eq!(left.tasks[0].id, a.id);
        assert!(left.last_task_id.is_empty());
        assert!(!task_path(&dir, &b.id).unwrap().exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reconcile_picks_up_orphan_file_and_drops_missing_entry() {
        let dir = temp_dir("reconcile");
        let meta = create_task(&dir, Some("保留".into()), None).unwrap();
        // 手工放入一个不在索引里的任务文件
        let orphan_id = "task-orphan-1";
        let text = serde_json::to_string_pretty(&project_with("孤儿任务", 5)).unwrap();
        std::fs::write(task_path(&dir, orphan_id).unwrap(), text).unwrap();
        // 索引里塞一个不存在的条目
        let mut idx = read_index(&dir);
        idx.tasks.push(TaskMeta {
            id: "task-ghost-1".into(),
            name: "幽灵".into(),
            created_at: 1,
            updated_at: 1,
            basemap_id: "default".into(),
            layer_count: 0,
            feature_count: 0,
        });
        write_index(&dir, &idx).unwrap();

        let list = list_tasks(&dir).unwrap();
        let ids: Vec<&str> = list.tasks.iter().map(|t| t.id.as_str()).collect();
        assert!(ids.contains(&meta.id.as_str()));
        assert!(ids.contains(&orphan_id));
        assert!(!ids.contains(&"task-ghost-1"));
        let orphan = list.tasks.iter().find(|t| t.id == orphan_id).unwrap();
        assert_eq!(orphan.name, "孤儿任务");
        assert_eq!(orphan.feature_count, 5);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn rejects_bad_ids_and_invalid_project() {
        let dir = temp_dir("invalid");
        assert!(load_task(&dir, "../evil").is_err());
        assert!(load_task(&dir, "a/b").is_err());
        assert!(save_task(&dir, "task-ok", &serde_json::json!({"foo": 1})).is_err());
        assert!(set_last_task(&dir, "task-missing").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn set_last_task_persists() {
        let dir = temp_dir("last");
        let a = create_task(&dir, Some("A".into()), None).unwrap();
        let b = create_task(&dir, Some("B".into()), None).unwrap();
        set_last_task(&dir, &a.id).unwrap();
        assert_eq!(list_tasks(&dir).unwrap().last_task_id, a.id);
        set_last_task(&dir, &b.id).unwrap();
        assert_eq!(list_tasks(&dir).unwrap().last_task_id, b.id);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
