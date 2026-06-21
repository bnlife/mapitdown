use mapitdown_lib::sources::user_source::parse_user_geojson;
use mapitdown_lib::sources::mediterranean::parse_mediterranean_geojson;
use mapitdown_lib::sources::natural_earth::parse_ne_shapefile;
use mapitdown_lib::sources::chgis::parse_chgis_shapefile;
use mapitdown_lib::models::FeatureKind;
use std::path::PathBuf;

/// fixtures/ 在项目根，src-tauri 的上一级目录。
fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("fixtures")
}

// ============================================================================
// parse_user_geojson 异常路径
// ============================================================================

/// 空文件：read_to_string 成功但 serde_json 反序列化失败
#[test]
fn empty_file_returns_err() {
    let path = fixtures_dir().join("empty_file.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "空文件应返回 Err");
    let msg = result.unwrap_err();
    println!("empty_file error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败") || msg.contains("读文件失败"),
        "错误信息应含 '解析GeoJSON失败' 或 '读文件失败'，实际: {}",
        msg
    );
}

/// 非 JSON 文本：serde_json 反序列化失败
#[test]
fn not_json_returns_err() {
    let path = fixtures_dir().join("not_json.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "非 JSON 文件应返回 Err");
    let msg = result.unwrap_err();
    println!("not_json error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败"),
        "错误信息应含 '解析GeoJSON失败'，实际: {}",
        msg
    );
}

/// 合法 JSON 但不是 FeatureCollection（是 Point）
#[test]
fn valid_json_not_fc_returns_err() {
    let path = fixtures_dir().join("valid_json_not_fc.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "非 FeatureCollection 的 JSON 应返回 Err");
    let msg = result.unwrap_err();
    println!("valid_json_not_fc error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败"),
        "错误信息应含 '解析GeoJSON失败'，实际: {}",
        msg
    );
}

/// 空 features 数组：合法 FeatureCollection，应返回 Ok 空列表
#[test]
fn empty_features_returns_ok_empty() {
    let path = fixtures_dir().join("empty_features.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_ok(), "空 features 应返回 Ok，实际: {:?}", result.err());
    assert_eq!(result.unwrap().len(), 0, "空 features 长度应为 0");
}

/// Feature 缺少 geometry 字段（完全没有 geometry 键）
/// 注意：geojson crate 在反序列化阶段就拒绝了缺键的 Feature，错误走"解析GeoJSON失败"路径。
/// 项目代码层的 "缺少 geometry" 校验在此场景不触发，但在 geometry:null 场景会触发
/// （见 feature_null_geometry_returns_err 测试）。
#[test]
fn feature_missing_geometry_returns_err() {
    let path = fixtures_dir().join("feature_missing_geometry.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "缺少 geometry 应返回 Err");
    let msg = result.unwrap_err();
    println!("feature_missing_geometry error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败"),
        "错误信息应含 '解析GeoJSON失败'，实际: {}",
        msg
    );
}

/// Geometry 类型是 GeometryCollection（不支持）
#[test]
fn geometry_collection_returns_err() {
    let path = fixtures_dir().join("geometry_collection.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "GeometryCollection 应返回 Err");
    let msg = result.unwrap_err();
    println!("geometry_collection error: {}", msg);
    assert!(
        msg.contains("GeometryCollection"),
        "错误信息应含 'GeometryCollection'，实际: {}",
        msg
    );
}

/// Point 只有 1 个坐标分量（缺少纬度）
/// 注意：geojson crate 在反序列化阶段就拒绝了 position 长度不足，错误走"解析GeoJSON失败"路径，
/// 项目代码层的 "坐标分量不足" 校验不会触发。
#[test]
fn point_one_coord_returns_err() {
    let path = fixtures_dir().join("point_one_coord.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "坐标分量不足应返回 Err");
    let msg = result.unwrap_err();
    println!("point_one_coord error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败"),
        "错误信息应含 '解析GeoJSON失败'，实际: {}",
        msg
    );
}

/// Polygon coordinates 为空数组（无外环）
#[test]
fn polygon_no_rings_returns_err() {
    let path = fixtures_dir().join("polygon_no_rings.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "无外环 Polygon 应返回 Err");
    let msg = result.unwrap_err();
    println!("polygon_no_rings error: {}", msg);
    assert!(
        msg.contains("外环"),
        "错误信息应含 '外环'，实际: {}",
        msg
    );
}

/// properties 为 null：合法 GeoJSON，应正常解析
#[test]
fn null_properties_returns_ok() {
    let path = fixtures_dir().join("null_properties.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_ok(), "null properties 应返回 Ok，实际: {:?}", result.err());
    let features = result.unwrap();
    assert_eq!(features.len(), 1, "应有 1 个要素");
    assert!(
        features[0].properties.is_null(),
        "properties 应为 Null，实际: {:?}",
        features[0].properties
    );
}

/// Feature 的 geometry 为 null（GeoJSON 标准允许，区别于"缺 geometry 键"）
/// geojson crate 把 null 解析成 None，项目代码 geom.rs 触发 "Feature 缺少 geometry" 校验
#[test]
fn feature_null_geometry_returns_err() {
    let path = fixtures_dir().join("feature_null_geometry.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "geometry:null 应返回 Err");
    let msg = result.unwrap_err();
    assert!(
        msg.contains("缺少 geometry"),
        "错误信息应含 '缺少 geometry'，实际: {}",
        msg
    );
}

// ============================================================================
// parse_mediterranean_geojson 异常路径（共享错误路径验证）
// ============================================================================

/// 地中海解析空文件 → 共享同样的 JSON 解析失败路径
#[test]
fn mediterranean_empty_file_returns_err() {
    let path = fixtures_dir().join("empty_file.geojson");
    let result = parse_mediterranean_geojson(path.to_str().unwrap(), false);
    assert!(result.is_err(), "地中海解析空文件应返回 Err");
    let msg = result.unwrap_err();
    println!("mediterranean_empty_file error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败") || msg.contains("读文件失败"),
        "错误信息应含 '解析GeoJSON失败' 或 '读文件失败'，实际: {}",
        msg
    );
}

// ============================================================================
// Shapefile 异常路径
// ============================================================================

/// NE Shapefile 打开损坏文件 → shapefile crate 解析失败
#[test]
fn ne_corrupt_shp_returns_err() {
    let path = fixtures_dir().join("corrupt.shp");
    let result = parse_ne_shapefile(path.to_str().unwrap(), FeatureKind::Normal);
    assert!(result.is_err(), "损坏的 NE .shp 应返回 Err");
    let msg = result.unwrap_err();
    println!("ne_corrupt_shp error: {}", msg);
}

/// CHGIS Shapefile 打开损坏文件 → shapefile crate 解析失败
#[test]
fn chgis_corrupt_shp_returns_err() {
    let path = fixtures_dir().join("corrupt.shp");
    let result = parse_chgis_shapefile(
        path.to_str().unwrap(),
        false,
        FeatureKind::Normal,
        "BEG_YR",
        "END_YR",
    );
    assert!(result.is_err(), "损坏的 CHGIS .shp 应返回 Err");
    let msg = result.unwrap_err();
    println!("chgis_corrupt_shp error: {}", msg);
}

// ============================================================================
// 文件不存在
// ============================================================================

/// 读取不存在的文件 → read_to_string 失败
#[test]
fn nonexistent_file_returns_err() {
    let path = fixtures_dir().join("does_not_exist.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "不存在的文件应返回 Err");
    let msg = result.unwrap_err();
    println!("nonexistent_file error: {}", msg);
    assert!(
        msg.contains("读文件失败"),
        "错误信息应含 '读文件失败'，实际: {}",
        msg
    );
}

// ============================================================================
// TD-2 Feature.id 异常样本集成测试
// ============================================================================
// GeoJSON 规范顶层 id 只能是字符串或数字。实际文件可能乱写。
// geojson crate 在反序列化阶段就拒绝非法 id 类型（null / bool / object），
// 错误走"解析GeoJSON失败"路径；合法类型（空字符串、极端数字）正常解析。

/// id 显式为 null：geojson crate 拒绝。
/// 错误信息含 "neither number type nor string type" 和 `null`。
/// 项目代码层的 parse_user_geojson 返回 Err（解析GeoJSON失败）。
#[test]
fn id_null_returns_err() {
    let path = fixtures_dir().join("id_null.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "id:null 应返回 Err，实际: {:?}", result.ok());
    let msg = result.unwrap_err();
    println!("id_null error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败"),
        "错误信息应含 '解析GeoJSON失败'，实际: {}",
        msg
    );
}

/// id 是布尔值 true：geojson crate 拒绝（Id 枚举只有 String/Number）。
/// 错误信息含 `true`。
#[test]
fn id_invalid_bool_returns_err() {
    let path = fixtures_dir().join("id_invalid_bool.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "id:true 应返回 Err，实际: {:?}", result.ok());
    let msg = result.unwrap_err();
    println!("id_invalid_bool error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败"),
        "错误信息应含 '解析GeoJSON失败'，实际: {}",
        msg
    );
}

/// id 是对象 {"foo":"bar"}：geojson crate 拒绝。
/// 错误信息含 `{"foo":"bar"}`。
#[test]
fn id_invalid_object_returns_err() {
    let path = fixtures_dir().join("id_invalid_object.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_err(), "id:object 应返回 Err，实际: {:?}", result.ok());
    let msg = result.unwrap_err();
    println!("id_invalid_object error: {}", msg);
    assert!(
        msg.contains("解析GeoJSON失败"),
        "错误信息应含 '解析GeoJSON失败'，实际: {}",
        msg
    );
}

/// id 是空字符串 ""：geojson crate 接受，解析为 Id::String("")。
/// 项目代码层返回 Ok，Feature.id == Some(Value::String(""))。
/// 说明：空字符串在技术上合法但语义上无意义，不做额外过滤。
#[test]
fn id_empty_string_returns_ok() {
    let path = fixtures_dir().join("id_empty_string.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_ok(), "id:'' 应返回 Ok，实际: {:?}", result.err());
    let features = result.unwrap();
    assert_eq!(features.len(), 1, "应有 1 个要素");
    assert_eq!(
        features[0].id,
        Some(serde_json::Value::String(String::new())),
        "空字符串 id 应解析为 Some(String(\"\"))，实际: {:?}",
        features[0].id
    );
}

/// id 是超大数字 999999999999999 和负数 -42：geojson crate 接受。
/// 项目代码层返回 Ok，id 值原样保留。
/// 说明：GeoJSON 规范允许任意数字 id；serde_json 用 f64 存储，
/// 999999999999999 在 f64 精度范围内精确表示（< 2^53）。
#[test]
fn id_extreme_number_returns_ok() {
    let path = fixtures_dir().join("id_extreme_number.geojson");
    let result = parse_user_geojson(path.to_str().unwrap());
    assert!(result.is_ok(), "极端数字 id 应返回 Ok，实际: {:?}", result.err());
    let features = result.unwrap();
    assert_eq!(features.len(), 2, "应有 2 个要素");

    // 第一个：超大正数
    let big = &features[0];
    let expected_big = serde_json::json!(999999999999999u64);
    assert_eq!(
        big.id, Some(expected_big),
        "超大数字 id 应保留，实际: {:?}",
        big.id
    );

    // 第二个：负数
    let neg = &features[1];
    let expected_neg = serde_json::json!(-42);
    assert_eq!(
        neg.id, Some(expected_neg),
        "负数 id 应保留，实际: {:?}",
        neg.id
    );
}
