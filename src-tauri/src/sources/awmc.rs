// sources/awmc.rs — AWMC 古地中海世界数据源（阶段4 4d）
// 16个 GeoJSON 文件，分 infra（Normal，不过滤）/ political（Territory，文件级时期过滤）。
// kind 按组标记，不按几何类型（urban_areas 是 MultiPolygon 但属 infra → Normal）。
// MultiLineString 不拍平（geom.rs 已正确保留 Multi*）。

use crate::models::{Bbox, Feature, FeatureKind};
use crate::sources::{geojson_collection_to_features, DataSource};
use std::path::PathBuf;

/// 文件级时期过滤（与 darmc.rs 同逻辑，infra 组不用）。
fn period_match(file_year: i64, period: Option<i64>, tolerance: i64) -> bool {
    match period {
        Some(year) => (year - file_year).abs() <= tolerance,
        None => true,
    }
}

/// 解析单个 AWMC GeoJSON 文件。kind 按组：is_political=true→Territory，false→Normal。
pub fn parse_awmc_geojson(path: &str, is_political: bool) -> Result<Vec<Feature>, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("[awmc] 读文件失败 {}: {}", path, e))?;
    let fc: geojson::FeatureCollection =
        serde_json::from_str(&content).map_err(|e| format!("[awmc] 解析GeoJSON失败 {}: {}", path, e))?;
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

/// AWMC 数据源。
pub struct AwmcSource {
    data_dir: PathBuf,
}

impl AwmcSource {
    pub fn new(data_dir: &std::path::Path) -> Self {
        AwmcSource {
            data_dir: data_dir.to_path_buf(),
        }
    }

    /// category → (相对路径, is_political, 政治年份)
    /// infra: is_political=false, year=None
    /// political: is_political=true, year=Some(...)
    fn layer_info(&self, category: &str) -> Option<(&str, bool, Option<i64>)> {
        // infra 6个
        let infra: &[(&str, &str)] = &[
            ("roads", "roads/roads.geojson"),
            ("aqueducts", "aqueducts/aqueducts.geojson"),
            ("canals", "canals/canals.geojson"),
            ("walls", "walls/walls.geojson"),
            ("urban_areas", "urban_areas/urban_areas.geojson"),
            (
                "regional_names",
                "regional_name_linework/regional_names_linework.geojson",
            ),
        ];
        // political 10个
        let political: &[(&str, &str, i64)] = &[
            (
                "persian_extent",
                "political_shading/persian_extent/extent_of_the_persian_empire.geojson",
                -500,
            ),
            (
                "alexanders_empire",
                "political_shading/alexanders_empire/alexanders_empire.geojson",
                -323,
            ),
            (
                "hasmonean",
                "political_shading/hasmonean/hasmonean_kingdom.geojson",
                -100,
            ),
            (
                "herod",
                "political_shading/herod/herods_kingdom.geojson",
                0,
            ),
            (
                "roman_bce_60",
                "political_shading/roman_empire_bce_60/roman_empire_bce_60.geojson",
                -60,
            ),
            (
                "senatorial",
                "political_shading/senatorial_province/roman_senatorial_provinces.geojson",
                0,
            ),
            (
                "roman_117",
                "political_shading/roman_empire_ce_117_extent/roman_empire_ce_117_extent.geojson",
                117,
            ),
            (
                "roman_200_extent",
                "political_shading/roman_empire_ce_200_extent/roman_empire_ce_200_extent.geojson",
                200,
            ),
            (
                "roman_200_provinces",
                "political_shading/roman_empire_ce_200_provinces/roman_empire_ce_200_provinces.geojson",
                200,
            ),
            (
                "roman_post_diocletian",
                "political_shading/roman_empire_provinces post_diocletian/roman_empire_provinces post_diocletian.geojson",
                300,
            ),
        ];
        // 查 infra
        for (key, path) in infra {
            if *key == category {
                return Some((path, false, None));
            }
        }
        // 查 political
        for (key, path, year) in political {
            if *key == category {
                return Some((path, true, Some(*year)));
            }
        }
        None
    }
}

impl DataSource for AwmcSource {
    fn categories(&self) -> Vec<(&str, &str)> {
        vec![
            ("roads", "道路"),
            ("aqueducts", "水渠"),
            ("canals", "运河"),
            ("walls", "城墙"),
            ("urban_areas", "城区"),
            ("regional_names", "区域地名线"),
            ("persian_extent", "波斯帝国"),
            ("alexanders_empire", "亚历山大帝国"),
            ("hasmonean", "哈斯蒙尼王朝"),
            ("herod", "希律王国"),
            ("roman_bce_60", "罗马帝国 BCE 60"),
            ("senatorial", "罗马元首行省"),
            ("roman_117", "罗马帝国 117CE"),
            ("roman_200_extent", "罗马帝国 200CE 疆域"),
            ("roman_200_provinces", "罗马帝国 200CE 行省"),
            ("roman_post_diocletian", "罗马帝国 戴克里先后"),
        ]
    }

    fn get_features(
        &self,
        category: &str,
        _bbox: &Bbox,
        period: Option<i64>,
    ) -> Result<Vec<Feature>, String> {
        let (rel_path, is_political, file_year) = self
            .layer_info(category)
            .ok_or_else(|| format!("[awmc] 未知 category: {}", category))?;
        // political 组做文件级时期过滤；infra 组不过滤
        if is_political {
            if let Some(year) = file_year {
                if !period_match(year, period, 200) {
                    return Ok(vec![]);
                }
            }
        }
        let path = self.data_dir.join(rel_path);
        parse_awmc_geojson(path.to_str().unwrap(), is_political)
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

    /// 4d 测试①：解析 roads 黄金样本 → MultiLineString、Normal
    #[test]
    fn parse_roads_sample() {
        let path = fixtures_dir().join("awmc_roads_sample.geojson");
        let features = parse_awmc_geojson(path.to_str().unwrap(), false).unwrap();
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

    /// 4d 测试②：解析 political 黄金样本 → MultiPolygon、Territory
    #[test]
    fn parse_political_sample() {
        let path = fixtures_dir().join("awmc_political_sample.geojson");
        let features = parse_awmc_geojson(path.to_str().unwrap(), true).unwrap();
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

    /// 4d 测试③：MultiLineString 不拍平（roads 的 geometry 是 MultiLineString 不是 LineString）
    #[test]
    fn multilinestring_not_flattened() {
        let path = fixtures_dir().join("awmc_roads_sample.geojson");
        let features = parse_awmc_geojson(path.to_str().unwrap(), false).unwrap();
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

    /// 4d 测试④：时期过滤 infra 不过滤 / political 按时期过滤
    #[test]
    fn period_filtering() {
        // infra 不过滤（period_match(None) = true）
        assert!(period_match(0, None, 200));
        // political: persian(-500), year=-500 命中
        assert!(period_match(-500, Some(-500), 200));
        // political: persian(-500), year=500 不命中（500-(-500)=1000>200）
        assert!(!period_match(-500, Some(500), 200));
        // categories 数量
        let src = AwmcSource::new(std::path::Path::new("."));
        assert_eq!(src.categories().len(), 16);
        // layer_info: infra 返回 (path, false, None)
        let (path, is_pol, year) = src.layer_info("roads").unwrap();
        assert!(!is_pol);
        assert!(year.is_none());
        // layer_info: political 返回 (path, true, Some)
        let (_, is_pol, year) = src.layer_info("persian_extent").unwrap();
        assert!(is_pol);
        assert_eq!(year, Some(-500));
    }
}
