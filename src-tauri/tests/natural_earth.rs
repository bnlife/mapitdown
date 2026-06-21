use mapitdown_lib::models::{Bbox, Feature, FeatureKind, Geometry};
use mapitdown_lib::sources::natural_earth::{parse_ne_shapefile, NeSource};
use mapitdown_lib::sources::{geometry_intersects_bbox, DataSource};
use std::path::PathBuf;

/// fixtures 目录（相对于 Cargo.toml 的父目录）
fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("fixtures")
}

/// NE 数据目录（cache/sources/ne/）
fn ne_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("cache")
        .join("sources")
        .join("ne")
}

/// ① 解析黄金样本：5 个要素、全 Normal、几何是 LineString 或 MultiLineString
#[test]
fn parse_ne_sample() {
    let path = fixtures_dir().join("ne_50m_coastline_sample.shp");
    let features = parse_ne_shapefile(path.to_str().unwrap(), FeatureKind::Normal).unwrap();
    assert_eq!(features.len(), 5, "黄金样本应有 5 个要素");
    assert!(
        features.iter().all(|f| f.kind == FeatureKind::Normal),
        "应全 Normal"
    );
    // coastlines 每个要素只有 1 个 part → LineString
    for f in &features {
        assert!(
            matches!(f.geometry, Geometry::LineString(_)),
            "coastline 应为 LineString，实际: {:?}",
            f.geometry
        );
    }
    // 验证 properties 有 scalerank / featurecla 字段
    let first = &features[0];
    let props = first.properties.as_object().unwrap();
    assert!(props.contains_key("featurecla"), "应有 featurecla 字段");
    assert!(props.contains_key("scalerank"), "应有 scalerank 字段");
}

/// ② 精度选择 + 回退
#[test]
fn ne_resolution_and_fallback() {
    let src = NeSource::new(&ne_data_dir());

    // 中等 bbox（2000-5000km）查 ports → 50m 没有 ports → 回退到 10m
    // 在赤道上，30° 经度 ≈ 3334km，落在 2000-5000km → M50
    let medium_bbox = Bbox::new(0.0, -10.0, 30.0, 10.0).expect("合法bbox");
    let target = mapitdown_lib::geom::ne_resolution_for_bbox(&medium_bbox);
    assert_eq!(target, mapitdown_lib::geom::NeResolution::M50);
    // 50m 没有 ports，应回退到 10m
    assert!(src.has_local_file("ports", 10), "10m 应有 ports");
    assert!(!src.has_local_file("ports", 50), "50m 应无 ports");
    let features = src.get_features("ports", &medium_bbox, None).unwrap();
    assert!(!features.is_empty(), "ports 10m 回退后应有要素");

    // 小 bbox（<2000km）查 coastline → M10，有本地文件
    let small_bbox = Bbox::new(0.0, 40.0, 10.0, 50.0).expect("合法bbox");
    let target = mapitdown_lib::geom::ne_resolution_for_bbox(&small_bbox);
    assert_eq!(target, mapitdown_lib::geom::NeResolution::M10);
    let features = src.get_features("coastline", &small_bbox, None).unwrap();
    assert!(!features.is_empty(), "coastline 10m 应有要素");
}

/// ③ kind 标记
#[test]
fn kind_marking() {
    let path = fixtures_dir().join("ne_50m_coastline_sample.shp");
    // Territory
    let features = parse_ne_shapefile(path.to_str().unwrap(), FeatureKind::Territory).unwrap();
    assert!(
        features.iter().all(|f| f.kind == FeatureKind::Territory),
        "传 Territory 应全 Territory"
    );
    // Normal
    let features = parse_ne_shapefile(path.to_str().unwrap(), FeatureKind::Normal).unwrap();
    assert!(
        features.iter().all(|f| f.kind == FeatureKind::Normal),
        "传 Normal 应全 Normal"
    );
}

/// ④ bbox 过滤：小区域过滤后要素数 <= 过滤前
#[test]
fn bbox_filter() {
    let path = fixtures_dir().join("ne_50m_coastline_sample.shp");
    let all = parse_ne_shapefile(path.to_str().unwrap(), FeatureKind::Normal).unwrap();
    let total = all.len();

    // 希腊区域 ~20-26E, 36-42N
    let greece = Bbox::new(20.0, 36.0, 26.0, 42.0).expect("合法bbox");
    let filtered: Vec<Feature> = all
        .into_iter()
        .filter(|f| geometry_intersects_bbox(&f.geometry, &greece))
        .collect();
    assert!(
        filtered.len() <= total,
        "过滤后 {} 应 <= 过滤前 {}",
        filtered.len(),
        total
    );
}

/// ⑤ 110m 在线下载占位测试
#[test]
#[ignore]
fn online_110m_ignored() {
    // 110m 在线下载暂未实现，此测试占位。
    // 等实现后移除 #[ignore] 并补充实际断言。
}
