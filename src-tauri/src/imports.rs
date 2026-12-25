// 批量导入管线：一次接收多个路径，逐个解析并规范成 FeatureCollection。
// 支持 GeoJSON（FC / Feature / 裸 Geometry）与点表 CSV（lng/lat 或 lon/lat 列）。

use crate::error::{AppError, Result};
use serde_json::{json, Map, Value};
use std::path::Path;

#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportResult {
    pub path: String,
    pub name: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collection: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub geometry_kinds: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feature_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
}

/// 批量导入入口：单文件失败不影响其余文件。
pub fn import_batch(paths: &[String]) -> Vec<ImportResult> {
    paths.iter().map(|p| import_one(p)).collect()
}

fn import_one(path: &str) -> ImportResult {
    let name = Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("layer")
        .to_string();

    let base = ImportResult {
        path: path.to_string(),
        name: name.clone(),
        ok: false,
        error: None,
        collection: None,
        geometry_kinds: None,
        feature_count: None,
        bbox: None,
    };

    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return fail(base, format!("读取文件失败: {}", e)),
    };

    let ext = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let fc = if ext == "csv" || ext == "tsv" {
        match csv_to_collection(&text, if ext == "tsv" { '\t' } else { ',' }) {
            Ok(v) => v,
            Err(e) => return fail(base, e.to_string()),
        }
    } else {
        match normalize_geojson(&text) {
            Ok(v) => v,
            Err(e) => return fail(base, e.to_string()),
        }
    };

    match summarize(&fc) {
        Ok((kinds, count, bbox)) => ImportResult {
            ok: true,
            collection: Some(fc),
            geometry_kinds: Some(kinds),
            feature_count: Some(count),
            bbox,
            ..base
        },
        Err(e) => fail(base, e.to_string()),
    }
}

fn fail(mut r: ImportResult, msg: String) -> ImportResult {
    log::warn!("[import] {} → {}", r.path, msg);
    r.ok = false;
    r.error = Some(msg);
    r
}

/// 把任意 GeoJSON 形态规范成 FeatureCollection，并给每个 feature 补 id。
pub fn normalize_geojson(text: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(text)
        .map_err(|e| AppError::Parse(format!("不是合法 JSON: {}", e)))?;
    let obj = v
        .as_object()
        .ok_or_else(|| AppError::Parse("顶层必须是对象".into()))?;
    let typ = obj.get("type").and_then(|t| t.as_str()).unwrap_or("");

    let features: Vec<Value> = match typ {
        "FeatureCollection" => obj
            .get("features")
            .and_then(|f| f.as_array())
            .cloned()
            .unwrap_or_default(),
        "Feature" => vec![v.clone()],
        "Point" | "MultiPoint" | "LineString" | "MultiLineString" | "Polygon"
        | "MultiPolygon" | "GeometryCollection" => {
            vec![json!({"type":"Feature","geometry":v.clone(),"properties":{}})]
        }
        _ => return Err(AppError::Parse(format!("不支持的 GeoJSON type: {}", typ))),
    };

    let out: Vec<Value> = features
        .into_iter()
        .enumerate()
        .filter_map(|(i, mut f)| {
            if !f.is_object() {
                return None;
            }
            let m = f.as_object_mut()?;
            if !m.contains_key("properties") {
                m.insert("properties".into(), Value::Object(Map::new()));
            }
            if !m.contains_key("id") {
                m.insert("id".into(), Value::String(format!("f-{}", i)));
            }
            m.insert("type".into(), Value::String("Feature".into()));
            Some(f)
        })
        .collect();

    Ok(json!({"type":"FeatureCollection","features":out}))
}

/// CSV → 点要素集合。表头需含 lng/lat（或 lon/latitude 等常见别名）。
fn csv_to_collection(text: &str, delim: char) -> Result<Value> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines
        .next()
        .ok_or_else(|| AppError::Parse("CSV 为空".into()))?;
    let headers: Vec<String> = split_csv_line(header_line, delim)
        .into_iter()
        .map(|h| h.trim().trim_matches('"').to_ascii_lowercase())
        .collect();

    let lng_idx = find_col(&headers, &["lng", "lon", "long", "longitude", "x", "经度"]);
    let lat_idx = find_col(&headers, &["lat", "latitude", "y", "纬度"]);
    let (lng_idx, lat_idx) = match (lng_idx, lat_idx) {
        (Some(a), Some(b)) => (a, b),
        _ => return Err(AppError::Parse("CSV 缺少经度/纬度列（lng, lat）".into())),
    };

    let mut features = Vec::new();
    for (i, line) in lines.enumerate() {
        let cols = split_csv_line(line, delim);
        let lng = cols.get(lng_idx).and_then(|s| s.trim().parse::<f64>().ok());
        let lat = cols.get(lat_idx).and_then(|s| s.trim().parse::<f64>().ok());
        let (lng, lat) = match (lng, lat) {
            (Some(a), Some(b)) if (-180.0..=180.0).contains(&a) && (-90.0..=90.0).contains(&b) => (a, b),
            _ => continue,
        };
        let mut props = Map::new();
        for (j, h) in headers.iter().enumerate() {
            if j != lng_idx && j != lat_idx {
                if let Some(val) = cols.get(j) {
                    props.insert(h.clone(), Value::String(val.trim().trim_matches('"').to_string()));
                }
            }
        }
        features.push(json!({
            "type":"Feature",
            "id": format!("csv-{}", i),
            "geometry":{"type":"Point","coordinates":[lng,lat]},
            "properties":Value::Object(props)
        }));
    }

    if features.is_empty() {
        return Err(AppError::Parse("CSV 中没有可用的坐标行".into()));
    }
    Ok(json!({"type":"FeatureCollection","features":features}))
}

fn find_col(headers: &[String], aliases: &[&str]) -> Option<usize> {
    aliases
        .iter()
        .find_map(|a| headers.iter().position(|h| h == a))
}

fn split_csv_line(line: &str, delim: char) -> Vec<String> {
    // 简易实现：支持引号包裹但不含转义逗号
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for c in line.chars() {
        match c {
            '"' => in_quotes = !in_quotes,
            c if c == delim && !in_quotes => {
                out.push(std::mem::take(&mut cur));
            }
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

/// 统计几何类型、要素数、bbox。
fn summarize(fc: &Value) -> Result<(Vec<String>, usize, Option<[f64; 4]>)> {
    let features = fc
        .get("features")
        .and_then(|f| f.as_array())
        .ok_or_else(|| AppError::Parse("缺少 features 数组".into()))?;

    let mut kinds: Vec<String> = Vec::new();
    let mut min_lng = f64::MAX;
    let mut min_lat = f64::MAX;
    let mut max_lng = f64::MIN;
    let mut max_lat = f64::MIN;
    let mut found = false;

    for f in features {
        if let Some(k) = f.pointer("/geometry/type").and_then(|t| t.as_str()) {
            if !kinds.contains(&k.to_string()) {
                kinds.push(k.to_string());
            }
        }
        if let Some(coords) = f.pointer("/geometry/coordinates") {
            collect_coords(coords, &mut |lng, lat| {
                found = true;
                min_lng = min_lng.min(lng);
                max_lng = max_lng.max(lng);
                min_lat = min_lat.min(lat);
                max_lat = max_lat.max(lat);
            });
        }
    }
    kinds.sort();
    let bbox = found.then_some([min_lng, min_lat, max_lng, max_lat]);
    Ok((kinds, features.len(), bbox))
}

/// 递归遍历任意嵌套的坐标数组，取出最底层 [lng, lat]。
fn collect_coords(v: &Value, cb: &mut impl FnMut(f64, f64)) {
    if let Value::Array(arr) = v {
        if let (Some(lng), Some(lat)) = (
            arr.first().and_then(|c| c.as_f64()),
            arr.get(1).and_then(|c| c.as_f64()),
        ) {
            // 最底层坐标对
            cb(lng, lat);
        } else {
            for item in arr {
                collect_coords(item, cb);
            }
        }
    }
}

/// 按 bbox 过滤要素（老项目 get_layer_features 的视口过滤思路，但这里是内存版）。
pub fn filter_by_bbox(fc: &Value, bbox: [f64; 4]) -> Value {
    let [min_lng, min_lat, max_lng, max_lat] = bbox;
    let empty = json!({"type":"FeatureCollection","features":[]});
    let Some(features) = fc.get("features").and_then(|f| f.as_array()) else {
        return empty;
    };
    let kept: Vec<Value> = features
        .iter()
        .filter(|f| {
            let mut hit = false;
            let mut inside = false;
            if let Some(coords) = f.pointer("/geometry/coordinates") {
                collect_coords(coords, &mut |lng, lat| {
                    hit = true;
                    if lng >= min_lng && lng <= max_lng && lat >= min_lat && lat <= max_lat {
                        inside = true;
                    }
                });
            }
            hit && inside
        })
        .cloned()
        .collect();
    json!({"type":"FeatureCollection","features":kept})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_bare_geometry() {
        let v = normalize_geojson(r#"{"type":"Point","coordinates":[1,2]}"#).unwrap();
        assert_eq!(v["features"].as_array().unwrap().len(), 1);
        assert_eq!(v["features"][0]["type"], "Feature");
    }

    #[test]
    fn normalize_feature_collection_adds_ids() {
        let v = normalize_geojson(
            r#"{"type":"FeatureCollection","features":[{"type":"Feature","geometry":{"type":"Point","coordinates":[1,2]},"properties":{}}]}"#,
        )
        .unwrap();
        assert!(v["features"][0].get("id").is_some());
    }

    #[test]
    fn summarize_polygon_bbox_and_kinds() {
        let v = normalize_geojson(
            r#"{"type":"Polygon","coordinates":[[[0,0],[2,0],[2,3],[0,3],[0,0]]]}"#,
        )
        .unwrap();
        let (kinds, count, bbox) = summarize(&v).unwrap();
        assert_eq!(kinds, vec!["Polygon"]);
        assert_eq!(count, 1);
        assert_eq!(bbox, Some([0.0, 0.0, 2.0, 3.0]));
    }

    #[test]
    fn csv_points() {
        let v = csv_to_collection("name,lng,lat\nA,120.1,30.2\nB,121.0,31.0\n", ',').unwrap();
        assert_eq!(v["features"].as_array().unwrap().len(), 2);
        assert_eq!(v["features"][0]["geometry"]["coordinates"][0], 120.1);
    }

    #[test]
    fn filter_bbox_works() {
        let v = normalize_geojson(
            r#"{"type":"FeatureCollection","features":[
                {"type":"Feature","geometry":{"type":"Point","coordinates":[10,10]},"properties":{}},
                {"type":"Feature","geometry":{"type":"Point","coordinates":[50,50]},"properties":{}}]}"#,
        )
        .unwrap();
        let kept = filter_by_bbox(&v, [0.0, 0.0, 20.0, 20.0]);
        assert_eq!(kept["features"].as_array().unwrap().len(), 1);
    }
}
