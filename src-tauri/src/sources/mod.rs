// sources/mod.rs — 数据源抽象 + 共享翻译（阶段4）
// 职责：定义统一接口 + GeoJSON→Feature 批量翻译。不提下载（下载是各源自己的事）。

pub mod user_source;
pub mod darmc;
pub mod awmc;
pub mod natural_earth;
pub mod chgis;

use crate::models::{Bbox, Feature};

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
