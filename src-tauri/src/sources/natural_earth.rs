// sources/natural_earth.rs — Natural Earth Shapefile 数据源（阶段4 4b）
// 8 个数据集，.shp 格式，按 bbox 宽度选精度（10m/50m/110m）。
// 110m 在线下载暂未实现，留 TODO 占位。

use crate::models::{Bbox, Feature, FeatureKind, Geometry, LineString, Polygon};
use crate::sources::{geometry_intersects_bbox, DataSource};
use std::path::{Path, PathBuf};

// ============================================================================
// 底层解析：Shapefile → Vec<Feature>
// ============================================================================

/// 解析单个 NE Shapefile 为 Feature 列表。
/// kind 由调用方指定（admin_0/1 → Territory，其余 → Normal）。
pub fn parse_ne_shapefile(path: &str, kind: FeatureKind) -> Result<Vec<Feature>, String> {
    let mut reader =
        shapefile::Reader::from_path(path).map_err(|e| format!("[NE] 打开文件失败 {}: {}", path, e))?;

    let mut features = Vec::new();

    for result in reader.iter_shapes_and_records() {
        let (shape, record) =
            result.map_err(|e| format!("[NE] 读取记录失败 {}: {}", path, e))?;

        let geometry = match shape_to_geometry(shape) {
            Ok(g) => g,
            Err(_) => continue, // NullShape / Multipoint / Multipatch / 数据异常 → 跳过
        };

        let properties = record_to_properties(&record);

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
// Shape → Geometry 转换
// ============================================================================

/// Trait 用于统一 Point/PointM/PointZ 的 x,y 访问。
trait HasXYPoint {
    fn x(&self) -> f64;
    fn y(&self) -> f64;
}

impl HasXYPoint for shapefile::Point {
    fn x(&self) -> f64 { self.x }
    fn y(&self) -> f64 { self.y }
}
impl HasXYPoint for shapefile::PointM {
    fn x(&self) -> f64 { self.x }
    fn y(&self) -> f64 { self.y }
}
impl HasXYPoint for shapefile::PointZ {
    fn x(&self) -> f64 { self.x }
    fn y(&self) -> f64 { self.y }
}

/// shapefile 点序列 → 项目的 LineString。
fn points_to_linestring<T: HasXYPoint>(pts: &[T]) -> LineString {
    pts.iter().map(|p| [p.x(), p.y()]).collect()
}

/// shapefile::Shape → 项目的 Geometry，无法识别或数据异常返回 Err。
pub fn shape_to_geometry(shape: shapefile::Shape) -> Result<Geometry, String> {
    use shapefile::Shape;

    match shape {
        // ---- Point 家族（各有不同内部类型，需分开匹配） ----
        Shape::Point(p) => Ok(Geometry::Point([p.x, p.y])),
        Shape::PointM(p) => Ok(Geometry::Point([p.x, p.y])),
        Shape::PointZ(p) => Ok(Geometry::Point([p.x, p.y])),

        // ---- Polyline 家族 ----
        Shape::Polyline(pl) => {
            let parts = pl.parts();
            if parts.len() == 1 {
                Ok(Geometry::LineString(points_to_linestring(&parts[0])))
            } else {
                let lines = parts.iter().map(|pts| points_to_linestring(pts)).collect();
                Ok(Geometry::MultiLineString(lines))
            }
        }
        Shape::PolylineM(pl) => {
            let parts = pl.parts();
            if parts.len() == 1 {
                Ok(Geometry::LineString(points_to_linestring(&parts[0])))
            } else {
                let lines = parts.iter().map(|pts| points_to_linestring(pts)).collect();
                Ok(Geometry::MultiLineString(lines))
            }
        }
        Shape::PolylineZ(pl) => {
            let parts = pl.parts();
            if parts.len() == 1 {
                Ok(Geometry::LineString(points_to_linestring(&parts[0])))
            } else {
                let lines = parts.iter().map(|pts| points_to_linestring(pts)).collect();
                Ok(Geometry::MultiLineString(lines))
            }
        }

        // ---- Polygon 家族 ----
        Shape::Polygon(pg) => {
            let polygons = rings_to_polygons(pg.rings());
            if polygons.len() == 1 {
                let poly = polygons.into_iter().next()
                    .ok_or_else(|| "[NE] Polygon shape rings 转换结果为空 (Shape::Polygon)".to_string())?;
                Ok(Geometry::Polygon(poly))
            } else {
                Ok(Geometry::MultiPolygon(polygons))
            }
        }
        Shape::PolygonM(pg) => {
            let polygons = rings_to_polygons(pg.rings());
            if polygons.len() == 1 {
                let poly = polygons.into_iter().next()
                    .ok_or_else(|| "[NE] Polygon shape rings 转换结果为空 (Shape::PolygonM)".to_string())?;
                Ok(Geometry::Polygon(poly))
            } else {
                Ok(Geometry::MultiPolygon(polygons))
            }
        }
        Shape::PolygonZ(pg) => {
            let polygons = rings_to_polygons(pg.rings());
            if polygons.len() == 1 {
                let poly = polygons.into_iter().next()
                    .ok_or_else(|| "[NE] Polygon shape rings 转换结果为空 (Shape::PolygonZ)".to_string())?;
                Ok(Geometry::Polygon(poly))
            } else {
                Ok(Geometry::MultiPolygon(polygons))
            }
        }

        // ---- 跳过 ----
        Shape::NullShape
        | Shape::Multipoint(_)
        | Shape::MultipointM(_)
        | Shape::MultipointZ(_)
        | Shape::Multipatch(_) => {
            Err("[NE] 不支持的 shape 类型（NullShape/Multipoint/Multipatch），跳过".to_string())
        }
    }
}

/// 从 Polygon/PolygonM/PolygonZ 的 rings 提取多边形。
fn rings_to_polygons<T: HasXYPoint + Copy>(rings: &[shapefile::PolygonRing<T>]) -> Vec<Polygon> {
    let mut polygons: Vec<Polygon> = Vec::new();
    for ring in rings {
        match ring {
            shapefile::PolygonRing::Outer(pts) => {
                polygons.push(Polygon {
                    exterior: points_to_linestring(pts),
                    interiors: Vec::new(),
                });
            }
            shapefile::PolygonRing::Inner(pts) => {
                if let Some(current) = polygons.last_mut() {
                    current.interiors.push(points_to_linestring(pts));
                }
            }
        }
    }
    polygons
}

// ============================================================================
// Record → properties（serde_json::Value::Object）
// ============================================================================

/// 把 dbase Record 转成 serde_json::Object。
fn record_to_properties(record: &shapefile::dbase::Record) -> serde_json::Value {
    use shapefile::dbase::FieldValue;

    let mut map = serde_json::Map::new();

    // Record 内部是 HashMap<String, FieldValue>，通过 AsRef 访问
    for (field_name, field_value) in record.as_ref().iter() {
        let json_val = match field_value {
            FieldValue::Character(Some(s)) => Some(serde_json::Value::String(s.clone())),
            FieldValue::Numeric(Some(n)) => {
                serde_json::Number::from_f64(*n).map(serde_json::Value::Number)
            }
            FieldValue::Logical(Some(b)) => Some(serde_json::Value::Bool(*b)),
            // Date / Character(None) / Numeric(None) / Logical(None) / 未知 → 跳过
            _ => None,
        };

        if let Some(val) = json_val {
            map.insert(field_name.clone(), val);
        }
    }

    serde_json::Value::Object(map)
}

// ============================================================================
// NeSource：DataSource trait 实现
// ============================================================================

/// Natural Earth 数据源。
pub struct NeSource {
    /// cache/sources/ne/ 目录
    data_dir: PathBuf,
}

impl NeSource {
    pub fn new(data_dir: &Path) -> Self {
        NeSource {
            data_dir: data_dir.to_path_buf(),
        }
    }

    /// 数据集的 kind（admin_0_countries / admin_1_states_provinces → Territory，其余 → Normal）。
    fn dataset_kind(dataset: &str) -> FeatureKind {
        match dataset {
            "admin_0_countries" | "admin_1_states_provinces" => FeatureKind::Territory,
            _ => FeatureKind::Normal,
        }
    }

    /// 数据集在各精度下的文件是否存在。
    pub fn has_local_file(&self, dataset: &str, scale: u32) -> bool {
        let path = self.shp_path(dataset, scale);
        path.exists()
    }

    /// 构造 .shp 文件路径。
    fn shp_path(&self, dataset: &str, scale: u32) -> PathBuf {
        let dir_name = format!("ne_{}m_{}", scale, dataset);
        let file_name = format!("ne_{}m_{}.shp", scale, dataset);
        self.data_dir.join(&dir_name).join(file_name)
    }
}

/// 8 个数据集定义：(key, 中文名)
const NE_DATASETS: &[(&str, &str)] = &[
    ("coastline", "海岸线"),
    ("lakes", "湖泊"),
    ("rivers_lake_centerlines", "河流中心线"),
    ("admin_0_countries", "国家"),
    ("admin_1_states_provinces", "省州"),
    ("populated_places", "城市"),
    ("ports", "港口"),
    ("urban_areas", "城区"),
];

impl DataSource for NeSource {
    fn categories(&self) -> Vec<(&str, &str)> {
        NE_DATASETS.iter().copied().collect()
    }

    fn get_features(
        &self,
        category: &str,
        bbox: &Bbox,
        _period: Option<i64>,
    ) -> Result<Vec<Feature>, String> {
        // 验证 category 合法
        let valid = NE_DATASETS.iter().any(|(k, _)| *k == category);
        if !valid {
            return Err(format!("[NE] 未知 category: {}", category));
        }

        let kind = Self::dataset_kind(category);

        // 按 bbox 宽度选目标精度
        let target = crate::geom::ne_resolution_for_bbox(bbox);

        // 回退策略：目标精度 → 次精度 → Err
        let scale = match target {
            crate::geom::NeResolution::M10 => {
                if self.has_local_file(category, 10) {
                    10
                } else if self.has_local_file(category, 50) {
                    50
                } else {
                    return Err("110m 在线下载暂未实现".to_string());
                }
            }
            crate::geom::NeResolution::M50 => {
                if self.has_local_file(category, 50) {
                    50
                } else if self.has_local_file(category, 10) {
                    10
                } else {
                    return Err("110m 在线下载暂未实现".to_string());
                }
            }
            crate::geom::NeResolution::M110 => {
                if self.has_local_file(category, 50) {
                    50
                } else if self.has_local_file(category, 10) {
                    10
                } else {
                    return Err("110m 在线下载暂未实现".to_string());
                }
            }
        };

        let path = self.shp_path(category, scale);
        let path_str = path.to_str().ok_or_else(|| "[NE] 路径包含非法 UTF-8".to_string())?;

        let all_features = parse_ne_shapefile(path_str, kind)?;

        // bbox 空间过滤
        let filtered: Vec<Feature> = all_features
            .into_iter()
            .filter(|f| geometry_intersects_bbox(&f.geometry, bbox))
            .collect();

        Ok(filtered)
    }
}

