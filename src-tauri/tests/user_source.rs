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

/// TD-15 C8 集成测试：带 _feature_kind 标记的 GeoJSON 解析后 kind 正确还原。
/// 覆盖 parse_user_geojson 全链路：geojson_feature_to_feature 读 _feature_kind → D4 规则。
///
/// 样本 4 个要素：
///   [0] Polygon + _feature_kind=Territory → Territory（_feature_kind 与 D4 一致）
///   [1] Point   + _feature_kind=Normal   → Normal（Point 不受 D4 影响，_feature_kind 生效）
///   [2] Point   + 无标记                 → Normal（默认值）
///   [3] Polygon + _feature_kind=Normal   → Normal（D4 不覆盖已明确指定的 _feature_kind）
#[test]
fn feature_kind_preserved_on_load() {
    let path = fixtures_dir().join("user_with_feature_kind_sample.geojson");
    let features = parse_user_geojson(path.to_str().unwrap()).unwrap();
    assert_eq!(features.len(), 4, "样本应有 4 个要素");

    // [0] Polygon + _feature_kind=Territory → Territory
    // geojson_feature_to_feature 读 _feature_kind=Territory 设 kind=Territory，
    // D4 再设 Polygon→Territory，两者一致，最终 Territory。
    assert_eq!(
        features[0].kind, FeatureKind::Territory,
        "Polygon + _feature_kind=Territory 应为 Territory"
    );

    // [1] Point + _feature_kind=Normal → Normal
    // geojson_feature_to_feature 读 _feature_kind=Normal 设 kind=Normal，
    // D4 只处理 Polygon/MultiPolygon，Point 不受影响，_feature_kind 值保留。
    assert_eq!(
        features[1].kind, FeatureKind::Normal,
        "Point + _feature_kind=Normal 应为 Normal（_feature_kind 保真）"
    );

    // [2] Point + 无标记 → Normal
    // geojson_feature_to_feature 无 _feature_kind → 默认 Normal，D4 不处理 Point。
    assert_eq!(
        features[2].kind, FeatureKind::Normal,
        "无 _feature_kind 的 Point 应默认 Normal"
    );

    // [3] Polygon + _feature_kind=Normal → Normal（D4 不覆盖已明确指定的 _feature_kind）
    // geojson_feature_to_feature 读 _feature_kind=Normal 设 kind=Normal，
    // D4 检测到 _feature_kind 存在，跳过覆盖，保留用户指定的 Normal。
    assert_eq!(
        features[3].kind, FeatureKind::Normal,
        "Polygon + _feature_kind=Normal 应保持 Normal（D4 不覆盖已指定的 _feature_kind）"
    );
}
