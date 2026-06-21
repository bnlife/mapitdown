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
            Ok(g) => g,
            Err(_) => continue,
        };

        let properties = record_to_properties(&record);
        let _ = (start_key, end_key); // 避免 unused 警告；时期过滤在 get_features 做

        features.push(Feature {
            geometry,
            properties,
            kind,
            id: None,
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
pub struct ChgisLayer {
    key: &'static str,
    label: &'static str,
    rel_path: &'static str,
    use_gbk: bool,
    pub kind: FeatureKind,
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
    pub fn find_layer(&self, category: &str) -> Option<&'static ChgisLayer> {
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

