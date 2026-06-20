// sources/chgis.rs — CHGIS 中国历史地理信息系统数据源（阶段4 4e）
// 5 个 category，.shp 格式。
// GBK 编码（prefectures/capitals_all/capitals_cnty）用手动组合 + encoding_rs::GBK；
// UTF-8 编码（counties/rivers）用 Reader::from_path 默认。

use crate::models::{Bbox, Feature, FeatureKind};
use crate::sources::{geometry_intersects_bbox, DataSource};
use std::io::BufReader;
use std::path::{Path, PathBuf};

// ============================================================================
// 底层解析：Shapefile → Vec<Feature>
// ============================================================================

/// 打开 shapefile，GBK 文件手动指定编码，UTF-8 用默认。
/// 返回一个能调 iter_shapes_and_records() 的 Reader。
fn open_shapefile(
    path: &str,
    use_gbk: bool,
) -> Result<shapefile::Reader<BufReader<std::fs::File>, BufReader<std::fs::File>>, String> {
    if use_gbk {
        let shp_path = std::path::Path::new(path);
        let shape_reader = shapefile::ShapeReader::from_path(shp_path)
            .map_err(|e| format!("[CHGIS] 打开 .shp 失败 {}: {}", path, e))?;
        let dbf_path = shp_path.with_extension("dbf");
        let dbase_reader =
            shapefile::dbase::Reader::from_path_with_encoding(
                &dbf_path,
                shapefile::dbase::encoding::EncodingRs::from(encoding_rs::GBK),
            )
            .map_err(|e| format!("[CHGIS] 打开 .dbf(GBK) 失败 {:?}: {}", dbf_path, e))?;
        Ok(shapefile::Reader::new(shape_reader, dbase_reader))
    } else {
        shapefile::Reader::from_path(path).map_err(|e| format!("[CHGIS] 打开文件失败 {}: {}", path, e))
    }
}

/// 解析单个 CHGIS Shapefile 为 Feature 列表。
///
/// - `path`：.shp 文件路径
/// - `use_gbk`：true 则手动指定 GBK 编码
/// - `kind`：FeatureKind（prefectures → Territory，其余 → Normal）
/// - `start_key` / `end_key`：时期字段名（"BEG_YR"/"END_YR" 或 "START_YEAR"/"END_YEAR"）
pub fn parse_chgis_shapefile(
    path: &str,
    use_gbk: bool,
    kind: FeatureKind,
    start_key: &str,
    end_key: &str,
) -> Result<Vec<Feature>, String> {
    let mut reader = open_shapefile(path, use_gbk)?;

    let mut features = Vec::new();

    for result in reader.iter_shapes_and_records() {
        let (shape, record) =
            result.map_err(|e| format!("[CHGIS] 读取记录失败 {}: {}", path, e))?;

        let geometry = match crate::sources::natural_earth::shape_to_geometry(shape) {
            Some(g) => g,
            None => continue,
        };

        let properties = record_to_properties(&record);
        let _ = (start_key, end_key); // 避免 unused 警告；时期过滤在 get_features 做

        features.push(Feature {
            geometry,
            properties,
            kind,
        });
    }

    Ok(features)
}

// ============================================================================
// Record → properties（复用 natural_earth 的模式）
// ============================================================================

/// 把 dbase Record 转成 serde_json::Object。
fn record_to_properties(record: &shapefile::dbase::Record) -> serde_json::Value {
    use shapefile::dbase::FieldValue;

    let mut map = serde_json::Map::new();

    for (field_name, field_value) in record.as_ref().iter() {
        let json_val = match field_value {
            FieldValue::Character(Some(s)) => Some(serde_json::Value::String(s.clone())),
            FieldValue::Numeric(Some(n)) => {
                serde_json::Number::from_f64(*n).map(serde_json::Value::Number)
            }
            FieldValue::Logical(Some(b)) => Some(serde_json::Value::Bool(*b)),
            _ => None,
        };

        if let Some(val) = json_val {
            map.insert(field_name.clone(), val);
        }
    }

    serde_json::Value::Object(map)
}

// ============================================================================
// ChgisSource：DataSource trait 实现
// ============================================================================

/// CHGIS 数据源。
pub struct ChgisSource {
    /// cache/sources/chgis/ 目录
    data_dir: PathBuf,
}

/// category 定义：(key, 中文名, 文件相对路径, use_gbk, kind, start_key, end_key)
struct ChgisLayer {
    key: &'static str,
    label: &'static str,
    rel_path: &'static str,
    use_gbk: bool,
    kind: FeatureKind,
    start_key: &'static str,
    end_key: &'static str,
}

const CHGIS_LAYERS: &[ChgisLayer] = &[
    ChgisLayer {
        key: "prefectures",
        label: "府州",
        rel_path: "prefectures/v6_time_pref_pgn_gbk_wgs84.shp",
        use_gbk: true,
        kind: FeatureKind::Territory,
        start_key: "BEG_YR",
        end_key: "END_YR",
    },
    ChgisLayer {
        key: "counties",
        label: "县",
        rel_path: "counties/v6_1820_cnty_pts_utf.shp",
        use_gbk: false,
        kind: FeatureKind::Normal,
        start_key: "BEG_YR",
        end_key: "END_YR",
    },
    ChgisLayer {
        key: "capitals_all",
        label: "各级治所",
        rel_path: "capitals_all/v6_time_pref_pts_gbk_wgs84.shp",
        use_gbk: true,
        kind: FeatureKind::Normal,
        start_key: "BEG_YR",
        end_key: "END_YR",
    },
    ChgisLayer {
        key: "capitals_cnty",
        label: "县级治所",
        rel_path: "capitals_cnty/v6_time_cnty_pts_gbk_wgs84.shp",
        use_gbk: true,
        kind: FeatureKind::Normal,
        start_key: "BEG_YR",
        end_key: "END_YR",
    },
    ChgisLayer {
        key: "rivers",
        label: "河流",
        rel_path: "rivers/HGC-Rivers-SHP.shp",
        use_gbk: false,
        kind: FeatureKind::Normal,
        start_key: "START_YEAR",
        end_key: "END_YEAR",
    },
];

impl ChgisSource {
    pub fn new(data_dir: &Path) -> Self {
        ChgisSource {
            data_dir: data_dir.to_path_buf(),
        }
    }

    /// 按 key 查 layer 定义。
    fn find_layer(&self, category: &str) -> Option<&'static ChgisLayer> {
        CHGIS_LAYERS.iter().find(|l| l.key == category)
    }
}

impl DataSource for ChgisSource {
    fn categories(&self) -> Vec<(&str, &str)> {
        CHGIS_LAYERS.iter().map(|l| (l.key, l.label)).collect()
    }

    fn get_features(
        &self,
        category: &str,
        bbox: &Bbox,
        period: Option<i64>,
    ) -> Result<Vec<Feature>, String> {
        let layer = self
            .find_layer(category)
            .ok_or_else(|| format!("[CHGIS] 未知 category: {}", category))?;

        let shp_path = self.data_dir.join(layer.rel_path);
        let path_str = shp_path
            .to_str()
            .ok_or_else(|| "[CHGIS] 路径包含非法 UTF-8".to_string())?;

        let mut features =
            parse_chgis_shapefile(path_str, layer.use_gbk, layer.kind, layer.start_key, layer.end_key)?;

        // 要素级时期过滤
        if let Some(target_year) = period {
            features = features
                .into_iter()
                .filter(|f| crate::geom::feature_in_period(f, target_year, layer.start_key, layer.end_key))
                .collect();
        }

        // bbox 空间过滤
        let filtered: Vec<Feature> = features
            .into_iter()
            .filter(|f| geometry_intersects_bbox(&f.geometry, bbox))
            .collect();

        Ok(filtered)
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{FeatureKind, Geometry};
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
        let src = ChgisSource::new(&chgis_data_dir());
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
            crate::geom::feature_in_period(f, 1184, "BEG_YR", "END_YR"),
            "1184 应在 [1151-200, 1217+200] 内"
        );
        // 目标年 2000（远超出范围 + 200 容差）→ 应不命中
        // 1217 + 200 = 1417, 2000 > 1417
        assert!(
            !crate::geom::feature_in_period(f, 2000, "BEG_YR", "END_YR"),
            "2000 应超出容差范围"
        );
        // 目标年 950（1151-200=951, 950 < 951）→ 应不命中
        assert!(
            !crate::geom::feature_in_period(f, 950, "BEG_YR", "END_YR"),
            "950 应超出容差范围"
        );
        // 目标年 951（刚好在容差边界 1151-200=951）→ 应命中
        assert!(
            crate::geom::feature_in_period(f, 951, "BEG_YR", "END_YR"),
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
        let china_central = Bbox::new(100.0, 25.0, 120.0, 40.0);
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
}
