// 工程文件：把视口、底图、叠加层组合、统一图层栈、图层数据打包成单个 JSON。
// 结构由前端定义，后端只负责读写、schema 校验与 v1 兼容升级，保持薄。

use crate::error::{AppError, Result};
use serde_json::Value;
use std::path::Path;

const SCHEMA: &str = "maploom.project/2";
const SCHEMA_V1: &str = "maploom.project/1";

pub fn new_project() -> Value {
    serde_json::json!({
        "schema": SCHEMA,
        "name": "未命名地图",
        "viewport": {"center":[105.0,35.0],"zoom":3.0,"bearing":0.0,"pitch":0.0},
        "basemap_id": "default",
        "overlays": [],
        "stack": [],
        "layers": []
    })
}

/// 校验工程对象的必备字段；保存工程与任务保存共用。
pub fn validate_project(project: &Value) -> Result<()> {
    let obj = project
        .as_object()
        .ok_or_else(|| AppError::Invalid("工程内容必须是对象".into()))?;
    for key in ["viewport", "layers", "basemap_id"] {
        if !obj.contains_key(key) {
            return Err(AppError::Invalid(format!("工程缺少 {} 字段", key)));
        }
    }
    Ok(())
}

pub fn save_project(path: &str, project: &Value) -> Result<()> {
    validate_project(project)?;
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(project)
        .map_err(|e| AppError::Parse(e.to_string()))?;
    std::fs::write(p, &text)?;
    log::info!("[project] 已保存 {} ({} 字节)", path, text.len());
    Ok(())
}

pub fn open_project(path: &str) -> Result<Value> {
    let text = std::fs::read_to_string(path)?;
    let mut v: Value = serde_json::from_str(&text)
        .map_err(|e| AppError::Parse(format!("工程文件不是合法 JSON: {}", e)))?;
    let schema = v.get("schema").and_then(|s| s.as_str()).unwrap_or("");
    if schema == SCHEMA_V1 {
        upgrade_v1(&mut v)?;
        log::info!("[project] 已把 v1 工程升级到 v2");
    } else if schema != SCHEMA {
        log::warn!("[project] 未知 schema({})，尝试兼容打开", schema);
    }
    if v.get("layers").and_then(|l| l.as_array()).is_none() {
        return Err(AppError::Invalid("工程文件缺少 layers 数组".into()));
    }
    Ok(v)
}

/// v1 只有 source_id（单底图）与 layers；升级时补 basemap_id / overlays / stack。
fn upgrade_v1(v: &mut Value) -> Result<()> {
    let obj = v
        .as_object_mut()
        .ok_or_else(|| AppError::Invalid("工程内容必须是对象".into()))?;
    let basemap = obj
        .get("source_id")
        .and_then(|s| s.as_str())
        .unwrap_or("default")
        .to_string();
    let stack: Vec<Value> = obj
        .get("layers")
        .and_then(|l| l.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|l| {
                    l.get("id")
                        .and_then(|i| i.as_str())
                        .map(|id| Value::String(format!("v:{id}")))
                })
                .collect()
        })
        .unwrap_or_default();
    obj.insert("schema".into(), Value::String(SCHEMA.into()));
    obj.insert("basemap_id".into(), Value::String(basemap));
    if !obj.contains_key("overlays") {
        obj.insert("overlays".into(), Value::Array(vec![]));
    }
    if !obj.contains_key("stack") || obj.get("stack").and_then(|s| s.as_array()).is_none() {
        obj.insert("stack".into(), Value::Array(stack));
    }
    Ok(())
}

/// 导出 GeoJSON 文件。
pub fn save_geojson(path: &str, collection: &Value) -> Result<()> {
    if collection.get("type").and_then(|t| t.as_str()) != Some("FeatureCollection") {
        return Err(AppError::Invalid("导出内容必须是 FeatureCollection".into()));
    }
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(collection)
        .map_err(|e| AppError::Parse(e.to_string()))?;
    std::fs::write(p, text)?;
    log::info!("[export] GeoJSON 已写入 {}", path);
    Ok(())
}

/// 导出 PNG：解码前端 canvas 生成的 data URL 后落盘。
pub fn save_png_data_url(path: &str, data_url: &str) -> Result<()> {
    let b64 = data_url
        .split_once(',')
        .map(|(_, v)| v)
        .ok_or_else(|| AppError::Invalid("PNG data URL 格式无效".into()))?;
    // 手写 base64 解码，避免额外依赖。
    let bytes = decode_base64(b64)
        .ok_or_else(|| AppError::Parse("PNG base64 解码失败".into()))?;
    if bytes.len() < 8 || &bytes[0..4] != b"\x89PNG" {
        return Err(AppError::Parse("内容不是 PNG".into()));
    }
    let p = Path::new(path);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(p, &bytes)?;
    log::info!("[export] PNG 已写入 {} ({} 字节)", path, bytes.len());
    Ok(())
}

fn decode_base64(s: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u8> {
        match c {
            b'A'..=b'Z' => Some(c - b'A'),
            b'a'..=b'z' => Some(c - b'a' + 26),
            b'0'..=b'9' => Some(c - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let mut buf = [0u8; 4];
        let mut valid = 0;
        for (i, &c) in chunk.iter().enumerate() {
            if c == b'=' {
                break;
            }
            buf[i] = val(c)?;
            valid += 1;
        }
        if valid < 2 {
            return None;
        }
        out.push((buf[0] << 2) | (buf[1] >> 4));
        if valid > 2 {
            out.push((buf[1] << 4) | (buf[2] >> 2));
        }
        if valid > 3 {
            out.push((buf[2] << 6) | buf[3]);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_project_has_v2_fields() {
        let v = new_project();
        assert_eq!(v["schema"], SCHEMA);
        assert_eq!(v["basemap_id"], "default");
        assert!(v["overlays"].is_array());
        assert!(v["stack"].is_array());
        assert!(v["layers"].is_array());
    }

    #[test]
    fn reject_invalid_project() {
        assert!(save_project("/tmp/unused.json", &serde_json::json!({"foo":1})).is_err());
    }

    #[test]
    fn upgrade_v1_builds_stack_from_layers() {
        let mut v = serde_json::json!({
            "schema": SCHEMA_V1,
            "name": "旧地图",
            "viewport": {"center":[105.0,35.0],"zoom":3.0},
            "source_id": "esri-imagery",
            "layers": [
                {"id":"layer-a","name":"A","visible":true,"kinds":[],"styles":{},
                 "collection":{"type":"FeatureCollection","features":[]}},
                {"id":"layer-b","name":"B","visible":true,"kinds":[],"styles":{},
                 "collection":{"type":"FeatureCollection","features":[]}}
            ]
        });
        upgrade_v1(&mut v).unwrap();
        assert_eq!(v["schema"], SCHEMA);
        assert_eq!(v["basemap_id"], "esri-imagery");
        assert_eq!(v["stack"], serde_json::json!(["v:layer-a", "v:layer-b"]));
        assert_eq!(v["overlays"], serde_json::json!([]));
    }

    #[test]
    fn upgrade_v1_keeps_existing_overlays() {
        let mut v = serde_json::json!({
            "schema": SCHEMA_V1,
            "source_id": "default",
            "overlays": [{"id":"ovl-1","source_id":"esri-boundaries","visible":true,"opacity":0.8}],
            "stack": ["r:ovl-1"],
            "layers": []
        });
        upgrade_v1(&mut v).unwrap();
        assert_eq!(v["stack"], serde_json::json!(["r:ovl-1"]));
        assert_eq!(v["overlays"].as_array().unwrap().len(), 1);
    }
}
