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
    pub fn layer_info(&self, category: &str) -> Option<(&str, bool)> {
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
            let path_str = path.to_str()
                .ok_or_else(|| format!("[mediterranean] 路径包含非法 UTF-8: {:?}", path))?;
            let content = std::fs::read_to_string(path_str)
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
            let path_str = path.to_str()
                .ok_or_else(|| format!("[mediterranean] 路径包含非法 UTF-8: {:?}", path))?;
            let all_features = parse_mediterranean_geojson(path_str, false)?;
            let filtered: Vec<Feature> = all_features
                .into_iter()
                .filter(|f| geometry_intersects_bbox(&f.geometry, bbox))
                .collect();
            Ok(filtered)
        }
    }
}

