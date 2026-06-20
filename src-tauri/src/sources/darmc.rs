// sources/darmc.rs — DARMC 罗马行省数据源（阶段4 4c）
// 6个 GeoJSON 文件，全 MultiPolygon，全 Territory。
// 时期过滤是文件级：文件名推断年份，period 在 ±200 内才返回。

use crate::models::{Bbox, Feature, FeatureKind};
use crate::sources::{geojson_collection_to_features, DataSource};
use std::path::PathBuf;

/// 文件级时期过滤：period 在 file_year±tolerance 内返回 true。
/// period=None 表示不过滤（始终返回 true）。
fn period_match(file_year: i64, period: Option<i64>, tolerance: i64) -> bool {
    match period {
        Some(year) => (year - file_year).abs() <= tolerance,
        None => true,
    }
}

/// 解析单个 DARMC GeoJSON 文件成 Feature 列表。全部 Territory。
/// 这是底层解析函数，测试用黄金样本调它。
pub fn parse_darmc_geojson(path: &str) -> Result<Vec<Feature>, String> {
    let content = std::fs::read_to_string(path)
        .map_err(|e| format!("[darmc] 读文件失败 {}: {}", path, e))?;
    let fc: geojson::FeatureCollection =
        serde_json::from_str(&content).map_err(|e| format!("[darmc] 解析GeoJSON失败 {}: {}", path, e))?;
    let mut features = geojson_collection_to_features(&fc)?;
    // DARMC 全部 Territory
    for f in &mut features {
        f.kind = FeatureKind::Territory;
    }
    Ok(features)
}

/// DARMC 数据源。
pub struct DarmcSource {
    data_dir: PathBuf,
}

impl DarmcSource {
    pub fn new(data_dir: &std::path::Path) -> Self {
        DarmcSource {
            data_dir: data_dir.to_path_buf(),
        }
    }

    /// category → (文件名, 年份)
    fn file_info(&self, category: &str) -> Option<(&str, i64)> {
        match category {
            "117CE" => Some(("DARMC_Provinces_117CE.geojson", 117)),
            "117CE_Clustered" => Some(("DARMC_Provinces_117CE_ClusteredProvinces.geojson", 117)),
            "303324CE" => Some(("DARMC_Provinces_303324CE.geojson", 303)),
            "303324CE_Dioceses" => {
                Some(("DARMC_Provinces_303324CE_Dioceses.geojson", 303))
            }
            "303324CE_ARSW" => Some(("DARMC_Provinces_303324CE_ARSW.geojson", 303)),
            "500CE" => Some(("DARMC_Provinces_500CE.geojson", 500)),
            _ => None,
        }
    }
}

impl DataSource for DarmcSource {
    fn categories(&self) -> Vec<(&str, &str)> {
        vec![
            ("117CE", "罗马行省 117CE"),
            ("117CE_Clustered", "罗马行省 117CE（聚类）"),
            ("303324CE", "罗马行省 303-324CE"),
            ("303324CE_Dioceses", "罗马行省 303-324CE（教区）"),
            ("303324CE_ARSW", "罗马行省 303-324CE（ARSW）"),
            ("500CE", "罗马行省 500CE"),
        ]
    }

    fn get_features(
        &self,
        category: &str,
        _bbox: &Bbox,
        period: Option<i64>,
    ) -> Result<Vec<Feature>, String> {
        let (filename, file_year) = self
            .file_info(category)
            .ok_or_else(|| format!("[darmc] 未知 category: {}", category))?;
        // 文件级时期过滤
        if !period_match(file_year, period, 200) {
            return Ok(vec![]); // 不在容差内，返回空
        }
        let path = self.data_dir.join(filename);
        parse_darmc_geojson(path.to_str().unwrap())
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

    /// 4c 测试①：解析 117CE 黄金样本 → 3个 Feature、全 Territory、全 MultiPolygon
    #[test]
    fn parse_darmc_sample() {
        let path = fixtures_dir().join("darmc_one_period.geojson");
        let features = parse_darmc_geojson(path.to_str().unwrap()).unwrap();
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

    /// 4c 测试②：时期过滤 period_match
    #[test]
    fn period_filter() {
        // 117CE 文件，year=117 命中
        assert!(period_match(117, Some(117), 200));
        // 117CE 文件，year=317 命中（317-117=200，刚好在容差内）
        assert!(period_match(117, Some(317), 200));
        // 117CE 文件，year=500 不命中（500-117=383>200）
        assert!(!period_match(117, Some(500), 200));
        // period=None 不过滤
        assert!(period_match(117, None, 200));
    }

    /// 4c 测试③：6个文件年份映射正确
    #[test]
    fn file_info_mapping() {
        let src = DarmcSource::new(std::path::Path::new("."));
        assert_eq!(src.file_info("117CE").unwrap().1, 117);
        assert_eq!(src.file_info("117CE_Clustered").unwrap().1, 117);
        assert_eq!(src.file_info("303324CE").unwrap().1, 303);
        assert_eq!(src.file_info("303324CE_Dioceses").unwrap().1, 303);
        assert_eq!(src.file_info("303324CE_ARSW").unwrap().1, 303);
        assert_eq!(src.file_info("500CE").unwrap().1, 500);
        assert!(src.file_info("unknown").is_none());
        // categories 数量
        assert_eq!(src.categories().len(), 6);
    }
}
