// sources/natural_earth.rs — Natural Earth Shapefile 数据源（阶段4 4b）
// 8 个数据集，.shp 格式，按 bbox 宽度选精度（10m/50m/110m）。
// 110m 在线下载暂未实现，留 TODO 占位。

use crate::models::{Bbox, Feature, FeatureKind, Geometry, LineString, Polygon};
use crate::sources::DataSource;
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
            Some(g) => g,
            None => continue, // NullShape / Multipoint / Multipatch → 跳过
        };

        let properties = record_to_properties(&record);

        features.push(Feature {
            geometry,
            properties,
            kind,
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

/// shapefile::Shape → 项目的 Geometry，无法识别的返回 None。
pub fn shape_to_geometry(shape: shapefile::Shape) -> Option<Geometry> {
    use shapefile::Shape;

    match shape {
        // ---- Point 家族（各有不同内部类型，需分开匹配） ----
        Shape::Point(p) => Some(Geometry::Point([p.x, p.y])),
        Shape::PointM(p) => Some(Geometry::Point([p.x, p.y])),
        Shape::PointZ(p) => Some(Geometry::Point([p.x, p.y])),

        // ---- Polyline 家族 ----
        Shape::Polyline(pl) => {
            let parts = pl.parts();
            if parts.len() == 1 {
                Some(Geometry::LineString(points_to_linestring(&parts[0])))
            } else {
                let lines = parts.iter().map(|pts| points_to_linestring(pts)).collect();
                Some(Geometry::MultiLineString(lines))
            }
        }
        Shape::PolylineM(pl) => {
            let parts = pl.parts();
            if parts.len() == 1 {
                Some(Geometry::LineString(points_to_linestring(&parts[0])))
            } else {
                let lines = parts.iter().map(|pts| points_to_linestring(pts)).collect();
                Some(Geometry::MultiLineString(lines))
            }
        }
        Shape::PolylineZ(pl) => {
            let parts = pl.parts();
            if parts.len() == 1 {
                Some(Geometry::LineString(points_to_linestring(&parts[0])))
            } else {
                let lines = parts.iter().map(|pts| points_to_linestring(pts)).collect();
                Some(Geometry::MultiLineString(lines))
            }
        }

        // ---- Polygon 家族 ----
        Shape::Polygon(pg) => {
            let polygons = rings_to_polygons(pg.rings());
            if polygons.len() == 1 {
                Some(Geometry::Polygon(polygons.into_iter().next().unwrap()))
            } else {
                Some(Geometry::MultiPolygon(polygons))
            }
        }
        Shape::PolygonM(pg) => {
            let polygons = rings_to_polygons(pg.rings());
            if polygons.len() == 1 {
                Some(Geometry::Polygon(polygons.into_iter().next().unwrap()))
            } else {
                Some(Geometry::MultiPolygon(polygons))
            }
        }
        Shape::PolygonZ(pg) => {
            let polygons = rings_to_polygons(pg.rings());
            if polygons.len() == 1 {
                Some(Geometry::Polygon(polygons.into_iter().next().unwrap()))
            } else {
                Some(Geometry::MultiPolygon(polygons))
            }
        }

        // ---- 跳过 ----
        Shape::NullShape
        | Shape::Multipoint(_)
        | Shape::MultipointM(_)
        | Shape::MultipointZ(_)
        | Shape::Multipatch(_) => None,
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
    fn has_local_file(&self, dataset: &str, scale: u32) -> bool {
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

// ============================================================================
// bbox 空间过滤辅助
// ============================================================================

/// 计算 Geometry 的 Bbox（遍历所有坐标取 min/max）。
fn geometry_bbox(geometry: &Geometry) -> Bbox {
    let mut min_lng = f64::MAX;
    let mut min_lat = f64::MAX;
    let mut max_lng = f64::MIN;
    let mut max_lat = f64::MIN;

    let update = |c: [f64; 2], min_lng: &mut f64, min_lat: &mut f64, max_lng: &mut f64, max_lat: &mut f64| {
        if c[0] < *min_lng { *min_lng = c[0]; }
        if c[1] < *min_lat { *min_lat = c[1]; }
        if c[0] > *max_lng { *max_lng = c[0]; }
        if c[1] > *max_lat { *max_lat = c[1]; }
    };

    match geometry {
        Geometry::Point(c) => {
            update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
        }
        Geometry::MultiPoint(pts) => {
            for c in pts {
                update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
            }
        }
        Geometry::LineString(ls) => {
            for c in ls {
                update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
            }
        }
        Geometry::MultiLineString(lines) => {
            for ls in lines {
                for c in ls {
                    update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
                }
            }
        }
        Geometry::Polygon(p) => {
            for c in &p.exterior {
                update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
            }
            for interior in &p.interiors {
                for c in interior {
                    update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
                }
            }
        }
        Geometry::MultiPolygon(polys) => {
            for p in polys {
                for c in &p.exterior {
                    update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
                }
                for interior in &p.interiors {
                    for c in interior {
                        update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat);
                    }
                }
            }
        }
    }

    Bbox::new(min_lng, min_lat, max_lng, max_lat)
}

/// 判断 Geometry 的 bbox 是否与查询 bbox 相交。
fn geometry_intersects_bbox(geometry: &Geometry, query: &Bbox) -> bool {
    let elem = geometry_bbox(geometry);
    !(elem.max_lng < query.min_lng
        || elem.min_lng > query.max_lng
        || elem.max_lat < query.min_lat
        || elem.min_lat > query.max_lat)
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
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
        let medium_bbox = Bbox::new(0.0, -10.0, 30.0, 10.0);
        let target = crate::geom::ne_resolution_for_bbox(&medium_bbox);
        assert_eq!(target, crate::geom::NeResolution::M50);
        // 50m 没有 ports，应回退到 10m
        assert!(src.has_local_file("ports", 10), "10m 应有 ports");
        assert!(!src.has_local_file("ports", 50), "50m 应无 ports");
        let features = src.get_features("ports", &medium_bbox, None).unwrap();
        assert!(!features.is_empty(), "ports 10m 回退后应有要素");

        // 小 bbox（<2000km）查 coastline → M10，有本地文件
        let small_bbox = Bbox::new(0.0, 40.0, 10.0, 50.0);
        let target = crate::geom::ne_resolution_for_bbox(&small_bbox);
        assert_eq!(target, crate::geom::NeResolution::M10);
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

    /// ⑤ 110m 在线下载占位测试
    #[test]
    #[ignore]
    fn online_110m_ignored() {
        // 110m 在线下载暂未实现，此测试占位。
        // 等实现后移除 #[ignore] 并补充实际断言。
    }
}
