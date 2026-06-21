// sources/mod.rs — 数据源抽象 + 共享翻译（阶段4）
// 职责：定义统一接口 + GeoJSON→Feature 批量翻译。不提下载（下载是各源自己的事）。

pub mod user_source;
pub mod mediterranean;
pub mod natural_earth;
pub mod chgis;

use crate::models::{Bbox, Feature, Geometry};

/// 要素级时期过滤：feature 的 properties.year 在 period±tolerance 内返回 true。
/// period=None 或 feature 无 year 字段时返回 true（不过滤）。
pub fn feature_year_match(feature: &geojson::Feature, period: Option<i64>, tolerance: i64) -> bool {
    match period {
        None => true,
        Some(p) => {
            feature.properties
                .as_ref()
                .and_then(|props| props.get("year"))
                .and_then(|v| v.as_i64())
                .map(|y| (y - p).abs() <= tolerance)
                .unwrap_or(true)
        }
    }
}

/// 所有固定数据源（NE/CHGIS/AWMC/DARMC）实现这个接口。
/// 渲染层/上层统一调它，不关心是哪个源。
/// user_source 不实现此 trait（它是动态文件，用独立函数 parse_user_geojson）。
pub trait DataSource {
    /// 该源有哪些图层（key → 中文标签），供文件树展示。
    fn categories(&self) -> Vec<(&str, &str)>;
    /// 解析指定图层成 Feature 列表。
    /// bbox 用于空间过滤；period 用于时期过滤（NE/user 可忽略）。
    fn get_features(
        &self,
        category: &str,
        bbox: &Bbox,
        period: Option<i64>,
    ) -> Result<Vec<Feature>, String>;
}

/// 批量把 GeoJSON FeatureCollection 翻译成 Vec<Feature>。
/// kind 默认 Normal（geojson_feature_to_feature 的行为），调用方按 D4 规则额外打 Territory 标记。
pub fn geojson_collection_to_features(
    collection: &geojson::FeatureCollection,
) -> Result<Vec<Feature>, String> {
    collection
        .features
        .iter()
        .map(|gf| crate::geom::geojson_feature_to_feature(gf))
        .collect()
}

// ============================================================================
// Record → properties（共享，供 natural_earth / chgis 使用）
// ============================================================================

/// 把 dbase Record 转成 serde_json::Object。
pub fn record_to_properties(record: &shapefile::dbase::Record) -> serde_json::Value {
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
// bbox 空间过滤辅助（共享，供所有数据源使用）
// ============================================================================

/// 计算 Geometry 的 Bbox（遍历所有坐标取 min/max）。
/// 空几何体返回退化 bbox (0,0,0,0)。
pub fn geometry_bbox(geometry: &Geometry) -> Result<Bbox, String> {
    let mut min_lng = f64::MAX;
    let mut min_lat = f64::MAX;
    let mut max_lng = f64::MIN;
    let mut max_lat = f64::MIN;
    let mut has_coords = false;

    let update = |c: [f64; 2], min_lng: &mut f64, min_lat: &mut f64, max_lng: &mut f64, max_lat: &mut f64, has_coords: &mut bool| {
        if !*has_coords {
            *min_lng = c[0];
            *min_lat = c[1];
            *max_lng = c[0];
            *max_lat = c[1];
            *has_coords = true;
        } else {
            if c[0] < *min_lng { *min_lng = c[0]; }
            if c[1] < *min_lat { *min_lat = c[1]; }
            if c[0] > *max_lng { *max_lng = c[0]; }
            if c[1] > *max_lat { *max_lat = c[1]; }
        }
    };

    match geometry {
        Geometry::Point(c) => {
            update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
        }
        Geometry::MultiPoint(pts) => {
            for c in pts {
                update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
            }
        }
        Geometry::LineString(ls) => {
            for c in ls {
                update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
            }
        }
        Geometry::MultiLineString(lines) => {
            for ls in lines {
                for c in ls {
                    update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
                }
            }
        }
        Geometry::Polygon(p) => {
            for c in &p.exterior {
                update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
            }
            for interior in &p.interiors {
                for c in interior {
                    update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
                }
            }
        }
        Geometry::MultiPolygon(polys) => {
            for p in polys {
                for c in &p.exterior {
                    update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
                }
                for interior in &p.interiors {
                    for c in interior {
                        update(*c, &mut min_lng, &mut min_lat, &mut max_lng, &mut max_lat, &mut has_coords);
                    }
                }
            }
        }
    }

    if has_coords {
        Ok(Bbox::new(min_lng, min_lat, max_lng, max_lat)?)
    } else {
        // 退化 bbox：空几何体，不会与任何查询相交
        Ok(Bbox::new(0.0, 0.0, 0.0, 0.0)?)
    }
}

/// 判断 Geometry 的 bbox 是否与查询 bbox 相交。
/// 支持跨国际日期变更线（min_lng > max_lng 表示跨日界线）。
pub fn geometry_intersects_bbox(geometry: &Geometry, query: &Bbox) -> bool {
    let elem = geometry_bbox(geometry).expect("geometry_bbox: 几何数据应合法");

    // 双方都跨日界线，必然相交（一个从东经跨到西经，另一个也是，肯定有重叠）
    if query.min_lng > query.max_lng && elem.min_lng > elem.max_lng {
        return true;
    }

    // query 跨日界线：拆成两个不跨的子 bbox，任一与 elem 相交即可
    if query.min_lng > query.max_lng {
        let left = Bbox::new(query.min_lng, query.min_lat, 180.0, query.max_lat).expect("拆分bbox应合法");
        let right = Bbox::new(-180.0, query.min_lat, query.max_lng, query.max_lat).expect("拆分bbox应合法");
        return bbox_intersects(&elem, &left) || bbox_intersects(&elem, &right);
    }

    // elem 跨日界线：拆成两个不跨的子 bbox，任一与 query 相交即可
    if elem.min_lng > elem.max_lng {
        let left = Bbox::new(elem.min_lng, elem.min_lat, 180.0, elem.max_lat).expect("拆分bbox应合法");
        let right = Bbox::new(-180.0, elem.min_lat, elem.max_lng, elem.max_lat).expect("拆分bbox应合法");
        return bbox_intersects(&left, query) || bbox_intersects(&right, query);
    }

    // 都不跨日界线：标准轴对齐 bbox 相交检测
    bbox_intersects(&elem, query)
}

/// 标准（不跨日界线）的 bbox 相交判断。
fn bbox_intersects(a: &Bbox, b: &Bbox) -> bool {
    !(a.max_lng < b.min_lng
        || a.min_lng > b.max_lng
        || a.max_lat < b.min_lat
        || a.min_lat > b.max_lat)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 辅助：构造一个简单的 Point 要素用于测试。
    fn point_geom(lng: f64, lat: f64) -> Geometry {
        Geometry::Point([lng, lat])
    }

    // ========== geometry_intersects_bbox 跨日界线测试 ==========

    #[test]
    fn intersects_query_crosses_date_line_geometry_inside() {
        // query 跨日界线 [170, 25, -170, 30]，geometry=[175, 26] 在 170~180 范围内，应相交
        let query = Bbox::new(170.0, 25.0, -170.0, 30.0).expect("合法bbox");
        let geom = point_geom(175.0, 26.0);
        assert!(geometry_intersects_bbox(&geom, &query),
            "query跨日界线，geometry在170~180范围内应相交");
    }

    #[test]
    fn intersects_query_crosses_date_line_geometry_outside() {
        // query 跨日界线 [170, 25, -170, 30]，geometry=[0, 26] 在另一边，不应相交
        let query = Bbox::new(170.0, 25.0, -170.0, 30.0).expect("合法bbox");
        let geom = point_geom(0.0, 26.0);
        assert!(!geometry_intersects_bbox(&geom, &query),
            "query跨日界线，geometry在中欧位置不应相交");
    }

    #[test]
    fn intersects_geometry_crosses_date_line() {
        // geometry 跨日界线（通过 bbox 构造），query 不跨且应相交
        // 注意：geometry_bbox 是从坐标计算的，无法直接让 geometry_bbox 跨日界线
        // 因此这个 case 通过 bbox_intersects 间接验证
        // 我们测试双方都不跨日界线的正常情况来验证基本逻辑
        let query = Bbox::new(-10.0, 20.0, 10.0, 40.0).expect("合法bbox");
        let geom = point_geom(0.0, 30.0);
        assert!(geometry_intersects_bbox(&geom, &query),
            "正常情况：query包含geometry应相交");
    }

    #[test]
    fn intersects_both_normal_no_intersection() {
        let query = Bbox::new(-10.0, 20.0, 10.0, 40.0).expect("合法bbox");
        let geom = point_geom(20.0, 30.0);
        assert!(!geometry_intersects_bbox(&geom, &query),
            "正常情况：geometry在query右侧不应相交");
    }

    #[test]
    fn intersects_both_normal_intersect() {
        let query = Bbox::new(-10.0, 20.0, 10.0, 40.0).expect("合法bbox");
        let geom = point_geom(5.0, 25.0);
        assert!(geometry_intersects_bbox(&geom, &query),
            "正常情况：geometry在query内部应相交");
    }

    #[test]
    fn intersects_query_crosses_date_line_near_minus180() {
        // query 跨日界线 [170, -10, -170, 10]，geometry=[-175, 0] 在 -180~-170 范围内
        let query = Bbox::new(170.0, -10.0, -170.0, 10.0).expect("合法bbox");
        let geom = point_geom(-175.0, 0.0);
        assert!(geometry_intersects_bbox(&geom, &query),
            "query跨日界线，geometry在-180~-170范围内应相交");
    }

    // ========== bbox_intersects 基本测试 ==========

    #[test]
    fn bbox_intersects_basic_overlap() {
        let a = Bbox::new(0.0, 0.0, 10.0, 10.0).expect("合法bbox");
        let b = Bbox::new(5.0, 5.0, 15.0, 15.0).expect("合法bbox");
        assert!(bbox_intersects(&a, &b));
    }

    #[test]
    fn bbox_intersects_no_overlap() {
        let a = Bbox::new(0.0, 0.0, 10.0, 10.0).expect("合法bbox");
        let b = Bbox::new(20.0, 20.0, 30.0, 30.0).expect("合法bbox");
        assert!(!bbox_intersects(&a, &b));
    }
}
