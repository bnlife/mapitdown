// sources/mediterranean.rs — 古地中海世界数据源（合并自 awmc + darmc）
// 8个图层：infra 6个（道路/引水渠/运河/城墙/城区/区域名标注）+ political 2个（政治区域/行省边界）。
// infra 全 Normal，不做过滤；political 全 Territory，要素级 year 过滤。

use crate::models::{Bbox, Feature, FeatureKind};
use crate::sources::{feature_year_match, geometry_intersects_bbox, geojson_collection_to_features, DataSource};
use std::path::PathBuf;

/// 解析单个地中海 GeoJSON 文件。kind 按组：is_political=true→Territory，false→Normal。
/// 这是底层解析函数，测试用黄金样本调它。
pub fn parse_mediterranean_geojson(path: &str, is_political: bool) -> Result<Vec<Feature>, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("[mediterranean] 读文件失败 {}: {}", path, e))?;
    let fc: geojson::FeatureCollection =
        serde_json::from_str(&content).map_err(|e| format!("[mediterranean] 解析GeoJSON失败 {}: {}", path, e))?;
    let mut features = geojson_collection_to_features(&fc)?;
    for f in &mut features {
        f.kind = if is_political {
            FeatureKind::Territory
        } else {
            FeatureKind::Normal
        };
    }
    Ok(features)
}

/// 地中海数据源。
pub struct MediterraneanSource {
    data_dir: PathBuf,
}

impl MediterraneanSource {
    pub fn new(data_dir: &std::path::Path) -> Self {
        MediterraneanSource {
            data_dir: data_dir.to_path_buf(),
        }
    }

    /// category → (相对路径, is_political)
    /// infra: is_political=false
    /// political: is_political=true，要素级过滤
    fn layer_info(&self, category: &str) -> Option<(&str, bool)> {
        match category {
            // infra 6个，不过滤
            "roads" => Some(("infrastructure/roads.geojson", false)),
            "aqueducts" => Some(("infrastructure/aqueducts.geojson", false)),
            "canals" => Some(("infrastructure/canals.geojson", false)),
            "walls" => Some(("infrastructure/walls.geojson", false)),
            "urban_areas" => Some(("settlements/urban_areas.geojson", false)),
            "regional_names" => Some(("regions/regional_names_linework.geojson", false)),
            // political 2个，要素级过滤
            "political_background" => {
                Some(("political_background/AWMC_Political_Shading_All_Periods.geojson", true))
            }
            "provinces" => Some(("provinces/DARMC_Provinces_All_Periods.geojson", true)),
            _ => None,
        }
    }
}

impl DataSource for MediterraneanSource {
    fn categories(&self) -> Vec<(&str, &str)> {
        vec![
            ("roads", "道路"),
            ("aqueducts", "引水渠"),
            ("canals", "运河"),
            ("walls", "城墙"),
            ("urban_areas", "城区"),
            ("regional_names", "区域名标注"),
            ("political_background", "政治区域"),
            ("provinces", "行省边界"),
        ]
    }

    fn get_features(
        &self,
        category: &str,
        bbox: &Bbox,
        period: Option<i64>,
    ) -> Result<Vec<Feature>, String> {
        let (rel_path, is_political) = self
            .layer_info(category)
            .ok_or_else(|| format!("[mediterranean] 未知 category: {}", category))?;
        let path = self.data_dir.join(rel_path);

        if is_political {
            // political 组：只读一次文件，要素级 year 过滤 + bbox 过滤后再转换
            let content = std::fs::read_to_string(path.to_str().unwrap())
                .map_err(|e| format!("[mediterranean] 读文件失败: {}", e))?;
            let fc: geojson::FeatureCollection = serde_json::from_str(&content)
                .map_err(|e| format!("[mediterranean] 解析失败: {}", e))?;
            let mut features = Vec::new();
            for gf in &fc.features {
                if feature_year_match(gf, period, 200) {
                    let mut f = crate::geom::geojson_feature_to_feature(gf)?;
                    f.kind = FeatureKind::Territory;
                    if geometry_intersects_bbox(&f.geometry, bbox) {
                        features.push(f);
                    }
                }
            }
            Ok(features)
        } else {
            // infra 组：先解析，再 bbox 过滤
            let all_features = parse_mediterranean_geojson(path.to_str().unwrap(), false)?;
            let filtered: Vec<Feature> = all_features
                .into_iter()
                .filter(|f| geometry_intersects_bbox(&f.geometry, bbox))
                .collect();
            Ok(filtered)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Geometry;
    use std::path::PathBuf;

    fn fixtures_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("fixtures")
    }

    /// 解析 roads 黄金样本 → MultiLineString、Normal
    #[test]
    fn parse_roads_sample() {
        let path = fixtures_dir().join("awmc_roads_sample.geojson");
        let features = parse_mediterranean_geojson(path.to_str().unwrap(), false).unwrap();
        assert_eq!(features.len(), 3, "roads 黄金样本应有 3 个要素");
        assert!(
            features.iter().all(|f| f.kind == FeatureKind::Normal),
            "infra 应全 Normal"
        );
        assert!(
            features
                .iter()
                .all(|f| matches!(f.geometry, Geometry::MultiLineString(_))),
            "应全 MultiLineString"
        );
    }

    /// 解析 political 黄金样本 → MultiPolygon、Territory
    #[test]
    fn parse_political_sample() {
        let path = fixtures_dir().join("awmc_political_sample.geojson");
        let features = parse_mediterranean_geojson(path.to_str().unwrap(), true).unwrap();
        assert_eq!(features.len(), 3, "political 黄金样本应有 3 个要素");
        assert!(
            features
                .iter()
                .all(|f| f.kind == FeatureKind::Territory),
            "political 应全 Territory"
        );
        assert!(
            features
                .iter()
                .all(|f| matches!(f.geometry, Geometry::MultiPolygon(_))),
            "应全 MultiPolygon"
        );
    }

    /// MultiLineString 不拍平（roads 的 geometry 是 MultiLineString 不是 LineString）
    #[test]
    fn multilinestring_not_flattened() {
        let path = fixtures_dir().join("awmc_roads_sample.geojson");
        let features = parse_mediterranean_geojson(path.to_str().unwrap(), false).unwrap();
        // 确保是 MultiLineString，不是 LineString
        for f in &features {
            assert!(
                matches!(f.geometry, Geometry::MultiLineString(_)),
                "MultiLineString 不应被拍平成 LineString"
            );
            assert!(
                !matches!(f.geometry, Geometry::LineString(_)),
                "不应是 LineString"
            );
        }
    }

    /// 类目数量 + layer_info 返回值格式
    #[test]
    fn period_filtering() {
        let src = MediterraneanSource::new(std::path::Path::new("."));
        assert_eq!(src.categories().len(), 8);
        // layer_info: infra 返回 (path, false)
        let (path, is_pol) = src.layer_info("roads").unwrap();
        assert!(!is_pol);
        assert!(path.contains("infrastructure/roads.geojson"));
        // layer_info: political 返回 (path, true)
        let (path, is_pol) = src.layer_info("political_background").unwrap();
        assert!(is_pol);
        assert!(path.contains("All_Periods"));
        // feature_year_match 基本用法
        use geojson::Feature as GfFeature;
        use geojson::Geometry as GfGeometry;
        use geojson::JsonObject;
        use geojson::Value as GfValue;
        let mut props = JsonObject::new();
        props.insert("year".into(), serde_json::json!(100));
        let gf = GfFeature {
            geometry: Some(GfGeometry::new(GfValue::Point(vec![0.0, 0.0]))),
            properties: Some(props),
            id: None,
            bbox: None,
            foreign_members: None,
        };
        assert!(feature_year_match(&gf, Some(117), 200));
        assert!(feature_year_match(&gf, None, 200));
        assert!(!feature_year_match(&gf, Some(500), 200));
        // 无 year 字段 → 不过滤
        let gf_no_year = GfFeature {
            geometry: Some(GfGeometry::new(GfValue::Point(vec![0.0, 0.0]))),
            properties: Some(JsonObject::new()),
            id: None,
            bbox: None,
            foreign_members: None,
        };
        assert!(feature_year_match(&gf_no_year, Some(500), 200));
    }

    /// AWMC 要素级过滤测试：year 在 period±tolerance 内才返回
    #[test]
    fn awmc_feature_level_filtering() {
        let path = fixtures_dir().join("awmc_political_year_sample.geojson");
        let content = std::fs::read_to_string(&path).unwrap();
        let fc: geojson::FeatureCollection = serde_json::from_str(&content).unwrap();
        assert_eq!(fc.features.len(), 3, "测试 fixture 应有 3 个要素");

        // period=117, tolerance=200 → year=100 命中（|100-117|=17），400/800 不命中
        let filtered: Vec<_> = fc.features.iter()
            .filter(|gf| feature_year_match(gf, Some(117), 200))
            .collect();
        assert_eq!(filtered.len(), 1, "period=117 应只返回 year=100");
        let year = filtered[0].properties.as_ref().unwrap().get("year").unwrap().as_i64().unwrap();
        assert_eq!(year, 100);

        // period=500, tolerance=200 → year=400 命中（|400-500|=100），100/800 不命中
        let filtered: Vec<_> = fc.features.iter()
            .filter(|gf| feature_year_match(gf, Some(500), 200))
            .collect();
        assert_eq!(filtered.len(), 1, "period=500 应只返回 year=400");
        let year = filtered[0].properties.as_ref().unwrap().get("year").unwrap().as_i64().unwrap();
        assert_eq!(year, 400);

        // period=None → 全返回
        let filtered: Vec<_> = fc.features.iter()
            .filter(|gf| feature_year_match(gf, None, 200))
            .collect();
        assert_eq!(filtered.len(), 3, "period=None 应返回全部 3 个要素");
    }

    /// 解析 DARMC 黄金样本 → 3个 Feature、全 Territory、全 MultiPolygon
    #[test]
    fn parse_darmc_sample() {
        let path = fixtures_dir().join("darmc_one_period.geojson");
        let features = parse_mediterranean_geojson(path.to_str().unwrap(), true).unwrap();
        assert_eq!(features.len(), 3, "黄金样本应有 3 个要素");
        assert!(
            features.iter().all(|f| f.kind == FeatureKind::Territory),
            "DARMC 应全 Territory"
        );
        assert!(
            features
                .iter()
                .all(|f| matches!(f.geometry, Geometry::MultiPolygon(_))),
            "应全 MultiPolygon"
        );
    }

    /// categories 含 provinces
    #[test]
    fn provinces_in_categories() {
        let src = MediterraneanSource::new(std::path::Path::new("."));
        let cats = src.categories();
        assert!(cats.iter().any(|(k, _)| *k == "provinces"), "categories 应含 provinces");
    }

    /// DARMC 要素级过滤测试
    #[test]
    fn darmc_feature_level_filtering() {
        let path = fixtures_dir().join("darmc_provinces_year_sample.geojson");
        let content = std::fs::read_to_string(&path).unwrap();
        let fc: geojson::FeatureCollection = serde_json::from_str(&content).unwrap();
        assert_eq!(fc.features.len(), 3, "测试 fixture 应有 3 个要素");

        // period=117, tolerance=200 → year=117 命中（0），400/800 不命中
        let filtered: Vec<_> = fc.features.iter()
            .filter(|gf| feature_year_match(gf, Some(117), 200))
            .collect();
        assert_eq!(filtered.len(), 1, "period=117 应只返回 year=117");
        let year = filtered[0].properties.as_ref().unwrap().get("year").unwrap().as_i64().unwrap();
        assert_eq!(year, 117);

        // period=500, tolerance=200 → year=400 命中（|400-500|=100），117/800 不命中
        let filtered: Vec<_> = fc.features.iter()
            .filter(|gf| feature_year_match(gf, Some(500), 200))
            .collect();
        assert_eq!(filtered.len(), 1, "period=500 应只返回 year=400");
        let year = filtered[0].properties.as_ref().unwrap().get("year").unwrap().as_i64().unwrap();
        assert_eq!(year, 400);

        // period=None → 全返回
        let filtered: Vec<_> = fc.features.iter()
            .filter(|gf| feature_year_match(gf, None, 200))
            .collect();
        assert_eq!(filtered.len(), 3, "period=None 应返回全部 3 个要素");
    }

    /// ⑥ bbox 过滤：小 bbox 过滤后要素数 <= 全球 bbox 要素数
    #[test]
    fn bbox_filter() {
        let path = fixtures_dir().join("awmc_roads_sample.geojson");
        let all = parse_mediterranean_geojson(path.to_str().unwrap(), false).unwrap();
        let total = all.len();

        // 小区域 bbox（希腊附近）
        let greece = Bbox::new(20.0, 36.0, 26.0, 42.0);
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
}
