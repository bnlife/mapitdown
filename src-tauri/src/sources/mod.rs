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
// bbox 空间过滤辅助（共享，供所有数据源使用）
// ============================================================================

/// 计算 Geometry 的 Bbox（遍历所有坐标取 min/max）。
pub fn geometry_bbox(geometry: &Geometry) -> Bbox {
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
pub fn geometry_intersects_bbox(geometry: &Geometry, query: &Bbox) -> bool {
    let elem = geometry_bbox(geometry);
    !(elem.max_lng < query.min_lng
        || elem.min_lng > query.max_lng
        || elem.max_lat < query.min_lat
        || elem.min_lat > query.max_lat)
}
