// sources/user_source.rs — 用户 GeoJSON 解析（阶段4 4a）
// 职责：读用户选的 GeoJSON 文件 → 翻译成 Feature → 按 D4 规则打 kind 标记。
// 不做时期过滤（D2：用户图层不受时期影响）。不实现 DataSource trait（动态文件，用独立函数）。

use crate::geom::geojson_feature_to_feature;
use crate::models::{Feature, FeatureKind, Geometry};

/// 解析用户 GeoJSON 文件成 Feature 列表。
/// D4 规则：Polygon/MultiPolygon → Territory；其余（Point/LineString/Multi*）→ Normal。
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
            // D4: Polygon/MultiPolygon → Territory
            if matches!(f.geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_)) {
                f.kind = FeatureKind::Territory;
            }
            Ok(f)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// fixtures/ 在项目根，src-tauri 的上一级目录。
    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("fixtures")
    }

    /// 4a 测试①：解析 Point 样本 → 154 个 Feature、全 Normal、全 Point
    #[test]
    fn parse_points_sample() {
        let path = fixtures_dir().join("user_points_sample.geojson");
        let features = parse_user_geojson(path.to_str().unwrap()).unwrap();
        assert_eq!(features.len(), 154, "城邦样本应有 154 个要素");
        assert!(features.iter().all(|f| f.kind == FeatureKind::Normal), "Point 应全 Normal");
        assert!(features.iter().all(|f| matches!(f.geometry, Geometry::Point(_))), "应全 Point");
    }

    /// 4a 测试②：解析 Polygon 样本 → 35 个 Feature、全 Territory、全 Polygon
    #[test]
    fn parse_polygons_sample() {
        let path = fixtures_dir().join("user_polygons_sample.geojson");
        let features = parse_user_geojson(path.to_str().unwrap()).unwrap();
        assert_eq!(features.len(), 35, "势力范围样本应有 35 个要素");
        assert!(features.iter().all(|f| f.kind == FeatureKind::Territory), "Polygon 应全 Territory");
        assert!(features.iter().all(|f| matches!(f.geometry, Geometry::Polygon(_))), "应全 Polygon");
    }

    /// 4a 测试③：properties 原样保留（name 字段在）
    #[test]
    fn properties_preserved() {
        let path = fixtures_dir().join("user_points_sample.geojson");
        let features = parse_user_geojson(path.to_str().unwrap()).unwrap();
        let first = &features[0];
        let props = first
            .properties
            .as_object()
            .expect("properties 应是对象");
        assert!(props.contains_key("name"), "properties 应保留 name 字段");
    }

    /// 4a 测试④：.geo.json 和 .json 后缀都支持（parse_user_geojson 不检查后缀，两个文件都能解析）
    #[test]
    fn both_extensions_supported() {
        let points = fixtures_dir().join("user_points_sample.geojson");
        let polygons = fixtures_dir().join("user_polygons_sample.geojson");
        assert!(parse_user_geojson(points.to_str().unwrap()).is_ok());
        assert!(parse_user_geojson(polygons.to_str().unwrap()).is_ok());
    }
}
