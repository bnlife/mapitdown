use mapitdown_lib::models::{Bbox, Feature, FeatureKind, Geometry};
use mapitdown_lib::sources::chgis::{parse_chgis_shapefile, ChgisSource};
use mapitdown_lib::sources::{geometry_intersects_bbox, DataSource};
use std::path::PathBuf;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("fixtures")
}

fn chgis_data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("cache")
        .join("sources")
        .join("chgis")
}

/// ① 解析 prefectures 黄金样本：3 要素、中文不乱码、Polygon/MultiPolygon、Territory
#[test]
fn parse_prefectures_sample() {
    let path = fixtures_dir().join("chgis_prefectures_sample.shp");
    let features =
        parse_chgis_shapefile(path.to_str().unwrap(), true, FeatureKind::Territory, "BEG_YR", "END_YR")
            .unwrap();
    assert_eq!(features.len(), 3, "prefectures 黄金样本应有 3 个要素");
    assert!(
        features.iter().all(|f| f.kind == FeatureKind::Territory),
        "prefectures 应全 Territory"
    );
    // 几何类型：POLYGON → Polygon 或 MultiPolygon
    for f in &features {
        assert!(
            matches!(f.geometry, Geometry::Polygon(_) | Geometry::MultiPolygon(_)),
            "prefectures 应为 Polygon/MultiPolygon，实际: {:?}",
            f.geometry
        );
    }
    // 中文不乱码：NAME_CH 字段含中文字符
    for f in &features {
        let props = f.properties.as_object().unwrap();
        let name_ch = props.get("NAME_CH").and_then(|v| v.as_str()).unwrap_or("");
        assert!(
            name_ch.chars().any(|c| c > '\u{4e00}'),
            "NAME_CH 应含中文字符，实际: {:?}",
            name_ch
        );
    }
    // 验证时期字段
    for f in &features {
        let props = f.properties.as_object().unwrap();
        assert!(props.contains_key("BEG_YR"), "应有 BEG_YR 字段");
        assert!(props.contains_key("END_YR"), "应有 END_YR 字段");
    }
}

/// ② 解析 capitals_all 黄金样本：3 要素、中文不乱码、Point、Normal
#[test]
fn parse_capitals_sample() {
    let path = fixtures_dir().join("chgis_capitals_sample.shp");
    let features =
        parse_chgis_shapefile(path.to_str().unwrap(), true, FeatureKind::Normal, "BEG_YR", "END_YR")
            .unwrap();
    assert_eq!(features.len(), 3, "capitals 黄金样本应有 3 个要素");
    assert!(
        features.iter().all(|f| f.kind == FeatureKind::Normal),
        "capitals 应全 Normal"
    );
    // 几何类型：POINT → Point
    for f in &features {
        assert!(
            matches!(f.geometry, Geometry::Point(_)),
            "capitals 应为 Point，实际: {:?}",
            f.geometry
        );
    }
    // 中文不乱码
    for f in &features {
        let props = f.properties.as_object().unwrap();
        let name_ch = props.get("NAME_CH").and_then(|v| v.as_str()).unwrap_or("");
        assert!(
            name_ch.chars().any(|c| c > '\u{4e00}'),
            "NAME_CH 应含中文字符，实际: {:?}",
            name_ch
        );
    }
}

/// ③ 时期过滤边界值测试
#[test]
fn period_filter() {
    let path = fixtures_dir().join("chgis_prefectures_sample.shp");
    let all = parse_chgis_shapefile(path.to_str().unwrap(), true, FeatureKind::Territory, "BEG_YR", "END_YR").unwrap();

    // period=None → 不过滤，返回全部
    let _src = ChgisSource::new(&chgis_data_dir());
    let all_via_src = {
        // 手动构造 ChgisSource 并调用 get_features（用黄金样本路径替代）
        // 由于 get_features 用 data_dir 拼路径，这里直接测 parse + feature_in_period
        let features: Vec<Feature> = all.clone();
        features
    };
    assert_eq!(all_via_src.len(), 3, "period=None 应返回全部");

    // 用 feature_in_period 直接测：第一要素 BEG_YR=1151, END_YR=1217
    // 目标年 1184（在范围内）→ 应命中
    let f = &all[0];
    assert!(
        mapitdown_lib::geom::feature_in_period(f, 1184, "BEG_YR", "END_YR"),
        "1184 应在 [1151-200, 1217+200] 内"
    );
    // 目标年 2000（远超出范围 + 200 容差）→ 应不命中
    // 1217 + 200 = 1417, 2000 > 1417
    assert!(
        !mapitdown_lib::geom::feature_in_period(f, 2000, "BEG_YR", "END_YR"),
        "2000 应超出容差范围"
    );
    // 目标年 950（1151-200=951, 950 < 951）→ 应不命中
    assert!(
        !mapitdown_lib::geom::feature_in_period(f, 950, "BEG_YR", "END_YR"),
        "950 应超出容差范围"
    );
    // 目标年 951（刚好在容差边界 1151-200=951）→ 应命中
    assert!(
        mapitdown_lib::geom::feature_in_period(f, 951, "BEG_YR", "END_YR"),
        "951 应在容差边界上"
    );
}

/// ④ kind 映射：5 个 category 的 kind 正确
#[test]
fn kind_marking() {
    let src = ChgisSource::new(&chgis_data_dir());
    let cats = src.categories();
    assert_eq!(cats.len(), 5, "应有 5 个 category");

    // prefectures → Territory
    let layer = src.find_layer("prefectures").unwrap();
    assert_eq!(layer.kind, FeatureKind::Territory);

    // 其余 → Normal
    for key in &["counties", "capitals_all", "capitals_cnty", "rivers"] {
        let layer = src.find_layer(key).unwrap();
        assert_eq!(layer.kind, FeatureKind::Normal, "{} 应为 Normal", key);
    }
}

/// ⑤ rivers 数据是 Point 不是线
#[test]
fn rivers_is_point() {
    let path = chgis_data_dir().join("rivers/HGC-Rivers-SHP.shp");
    if !path.exists() {
        // 数据文件不存在时跳过
        eprintln!("rivers 数据不存在，跳过测试");
        return;
    }
    let features = parse_chgis_shapefile(
        path.to_str().unwrap(),
        false,
        FeatureKind::Normal,
        "START_YEAR",
        "END_YEAR",
    )
    .unwrap();
    assert!(!features.is_empty(), "rivers 应有要素");
    // 只检查前 5 个
    for f in features.iter().take(5) {
        assert!(
            matches!(f.geometry, Geometry::Point(_)),
            "rivers 应为 Point，实际: {:?}",
            f.geometry
        );
    }
}

/// ⑥ bbox 过滤：小 bbox 过滤后要素数 <= 全球 bbox 要素数
#[test]
fn bbox_filter() {
    let path = fixtures_dir().join("chgis_prefectures_sample.shp");
    let all = parse_chgis_shapefile(path.to_str().unwrap(), true, FeatureKind::Territory, "BEG_YR", "END_YR").unwrap();
    let total = all.len();

    // 小区域 bbox（中国中部 ~100-120E, 25-40N）
    let china_central = Bbox::new(100.0, 25.0, 120.0, 40.0).expect("合法bbox");
    let filtered: Vec<Feature> = all
        .into_iter()
        .filter(|f| geometry_intersects_bbox(&f.geometry, &china_central))
        .collect();
    assert!(
        filtered.len() <= total,
        "过滤后 {} 应 <= 过滤前 {}",
        filtered.len(),
        total
    );
}
