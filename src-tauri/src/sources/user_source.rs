// sources/user_source.rs — 用户 GeoJSON 解析（阶段4 4a）
// 职责：读用户选的 GeoJSON 文件 → 翻译成 Feature → 按 D4 规则打 kind 标记。
// 不做时期过滤（D2：用户图层不受时期影响）。不实现 DataSource trait（动态文件，用独立函数）。

use crate::geom::geojson_feature_to_feature;
use crate::models::{Feature, FeatureKind, Geometry};

/// 解析用户 GeoJSON 文件成 Feature 列表。
/// D4 规则：Polygon/MultiPolygon → Territory；其余（Point/LineString/Multi*）→ Normal。
/// 但如果 properties._feature_kind 已明确指定（Normal 或 Territory），尊重它，
/// D4 只在 _feature_kind 不存在时作为默认值。
/// 文件假设 UTF-8 编码。支持 .geo.json 和 .json 等任意后缀（不检查后缀）。
pub fn parse_user_geojson(path: &str) -> Result<Vec<Feature>, String> {
    let content =
        std::fs::read_to_string(path).map_err(|e| format!("[user_source] 读文件失败 {}: {}", path, e))?;
    let fc: geojson::FeatureCollection =
        serde_json::from_str(&content).map_err(|e| format!("[user_source] 解析GeoJSON失败 {}: {}", path, e))?;
    fc.features
        .iter()
        .map(|gf| {
            let mut f = geojson_feature_to_feature(gf)?;
            // D4: Polygon/MultiPolygon → Territory（仅当 _feature_kind 未明确指定时）
            let has_explicit_kind = gf.properties
                .as_ref()
                .and_then(|p| p.get("_feature_kind"))
                .is_some();
            if !has_explicit_kind && matches!(f.geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_)) {
                f.kind = FeatureKind::Territory;
            }
            Ok(f)
        })
        .collect()
}

