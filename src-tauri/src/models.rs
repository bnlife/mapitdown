// models.rs — 纯数据结构（阶段3）
// 职责：定义贯穿全项目的几何/要素/图层/配置数据结构。
// 这里只有数据和派生方法，没有业务逻辑、没有 IO、没有网络。
// 业务逻辑（翻译/换算）在 geom.rs；解析在 sources/。
//
// 设计原则：
// - Geometry 用枚举（编译期类型安全，方案第五部分锁定）
// - Feature 带 FeatureKind（D4：区分普通地物 vs 疆域）
// - 坐标统一用 f64 的 [经度, 纬度]（GeoJSON 惯例，不是 x/y）
//
// 注：部分结构（Layer/ExportConfig/FeatureKind::Territory 等）是给后续阶段
// （4 数据源 / 6 导出 / 7 样式）准备的，本阶段尚未使用，故 allow(dead_code)。

#![allow(dead_code)]

/// 单个坐标点：[经度, 纬度]，单位度。
/// 约定与 GeoJSON 一致：第一个是经度（lng），第二个是纬度（lat）。
pub type Coord = [f64; 2];

/// 线/多边形环的坐标序列。
pub type LineString = Vec<Coord>;

/// 多边形 = 外环 + 若干内环（洞）。外环必填，内环可空。
#[derive(Debug, Clone)]
pub struct Polygon {
    pub exterior: LineString,
    pub interiors: Vec<LineString>,
}

/// 几何对象枚举。覆盖 GeoJSON 的 6 种几何类型。
#[derive(Debug, Clone)]
pub enum Geometry {
    Point(Coord),
    MultiPoint(Vec<Coord>),
    LineString(LineString),
    MultiLineString(Vec<LineString>),
    Polygon(Polygon),
    MultiPolygon(Vec<Polygon>),
}

/// D4 决策：要素的"种类"标记。
/// 渲染器需要这个来决定多边形按什么画——湖和唐朝疆界几何上都是 Polygon，
/// 渲染器看不出来，必须数据源打标记。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureKind {
    /// 普通地物：湖泊、河流、城市点、道路。
    Normal,
    /// 疆域/势力范围：罗马版图、唐朝疆界。
    Territory,
}

impl Default for FeatureKind {
    fn default() -> Self {
        FeatureKind::Normal
    }
}

/// 地理要素 = 几何 + 属性 + 种类标记。
/// properties 是任意键值对（来自 GeoJSON 的 properties，如名称、年份等）。
#[derive(Debug, Clone)]
pub struct Feature {
    pub geometry: Geometry,
    pub properties: serde_json::Value,
    pub kind: FeatureKind,
}

impl Feature {
    /// 用普通种类 + 空 properties 构造。
    pub fn normal(geometry: Geometry) -> Self {
        Feature {
            geometry,
            properties: serde_json::Value::Null,
            kind: FeatureKind::Normal,
        }
    }
}

/// 图层：一组同类要素 + 名称。
#[derive(Debug, Clone)]
pub struct Layer {
    pub name: String,
    pub features: Vec<Feature>,
}

/// 经纬度包围盒 [西经, 南纬, 东经, 北纬]，单位度。
/// 约定与 GeoJSON bbox 一致：[min_lng, min_lat, max_lng, max_lat]。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bbox {
    pub min_lng: f64,
    pub min_lat: f64,
    pub max_lng: f64,
    pub max_lat: f64,
}

impl Bbox {
    pub fn new(min_lng: f64, min_lat: f64, max_lng: f64, max_lat: f64) -> Self {
        Bbox {
            min_lng,
            min_lat,
            max_lng,
            max_lat,
        }
    }

    /// 东西跨度（经度差），单位度。
    pub fn lng_span(&self) -> f64 {
        self.max_lng - self.min_lng
    }

    /// 南北跨度（纬度差），单位度。
    pub fn lat_span(&self) -> f64 {
        self.max_lat - self.min_lat
    }

    /// 中心点 [lng, lat]。
    pub fn center(&self) -> Coord {
        [
            (self.min_lng + self.max_lng) / 2.0,
            (self.min_lat + self.max_lat) / 2.0,
        ]
    }
}

/// 导出配置（阶段6用，阶段3先定结构）。
/// 所有导出函数强制接受 bbox 参数（方案阶段6约束），这里不带 bbox——
/// bbox 在调用导出时单独传，因为每次框选都不同。
#[derive(Debug, Clone)]
pub struct ExportConfig {
    /// 导出像素宽度（由比例尺控件算出，阶段6/D1）。
    pub width: u32,
    /// 导出像素高度。
    pub height: u32,
    /// 是否输出矢量层（SVG）。无图层时只出 PNG。
    pub include_vector: bool,
    /// 是否输出 GeoJSON 备份。
    pub include_geojson: bool,
}

impl Default for ExportConfig {
    fn default() -> Self {
        ExportConfig {
            width: 1024,
            height: 1024,
            include_vector: true,
            include_geojson: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bbox_spans_and_center() {
        let b = Bbox::new(10.0, 20.0, 30.0, 40.0);
        assert!((b.lng_span() - 20.0).abs() < 1e-9);
        assert!((b.lat_span() - 20.0).abs() < 1e-9);
        assert_eq!(b.center(), [20.0, 30.0]);
    }

    #[test]
    fn feature_kind_default_is_normal() {
        assert_eq!(FeatureKind::default(), FeatureKind::Normal);
    }
}
