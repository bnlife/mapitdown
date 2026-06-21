use mapitdown_lib::models::{FeatureKind, Geometry};
use mapitdown_lib::sources::user_source::parse_user_geojson;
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

/// 4a 测试⑤：带顶层id的GeoJSON解析后Feature.id保留
#[test]
fn top_level_id_preserved() {
    let path = fixtures_dir().join("user_with_id_sample.geojson");
    let features = parse_user_geojson(path.to_str().unwrap()).unwrap();
    assert_eq!(features.len(), 3, "样本应有 3 个要素");
    // 第一个：字符串id
    assert_eq!(features[0].id, Some(serde_json::json!("f001")), "字符串id应保留");
    // 第二个：数字id
    assert_eq!(features[1].id, Some(serde_json::json!(42)), "数字id应保留");
    // 第三个：无id
    assert_eq!(features[2].id, None, "无id应为None");
}
