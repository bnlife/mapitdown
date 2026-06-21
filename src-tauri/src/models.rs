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
    pub id: Option<serde_json::Value>,
}

impl Feature {
    /// 用普通种类 + 空 properties 构造。
    pub fn normal(geometry: Geometry) -> Self {
        Feature {
            geometry,
            properties: serde_json::Value::Null,
            kind: FeatureKind::Normal,
            id: None,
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
    pub fn new(min_lng: f64, min_lat: f64, max_lng: f64, max_lat: f64) -> Result<Self, String> {
        if !min_lng.is_finite() { return Err(format!("Bbox::new: min_lng 不是有效数字: {}", min_lng)); }
        if !min_lat.is_finite() { return Err(format!("Bbox::new: min_lat 不是有效数字: {}", min_lat)); }
        if !max_lng.is_finite() { return Err(format!("Bbox::new: max_lng 不是有效数字: {}", max_lng)); }
        if !max_lat.is_finite() { return Err(format!("Bbox::new: max_lat 不是有效数字: {}", max_lat)); }
        if min_lat > max_lat { return Err(format!("Bbox::new: 纬度反序（min_lat={} > max_lat={}）", min_lat, max_lat)); }
        if !(min_lat >= -90.0 && min_lat <= 90.0) { return Err(format!("Bbox::new: min_lat={} 超出 [-90, 90]", min_lat)); }
        if !(max_lat >= -90.0 && max_lat <= 90.0) { return Err(format!("Bbox::new: max_lat={} 超出 [-90, 90]", max_lat)); }
        if !(min_lng >= -180.0 && min_lng <= 180.0) { return Err(format!("Bbox::new: min_lng={} 超出 [-180, 180]", min_lng)); }
        if !(max_lng >= -180.0 && max_lng <= 180.0) { return Err(format!("Bbox::new: max_lng={} 超出 [-180, 180]", max_lng)); }
        // 注意：允许 min_lng > max_lng（跨日界线，如 min_lng=170, max_lng=-170）
        Ok(Bbox {
            min_lng,
            min_lat,
            max_lng,
            max_lat,
        })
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
    /// 支持跨日界线 bbox（min_lng > max_lng 时正确计算中心经度）。
    pub fn center(&self) -> Coord {
        let center_lng = if self.min_lng > self.max_lng {
            // 跨日界线：在 [min_lng, max_lng+360] 区间取中点，再规范化到 [-180, 180]
            let raw = (self.min_lng + self.max_lng + 360.0) / 2.0;
            if raw > 180.0 { raw - 360.0 } else { raw }
        } else {
            (self.min_lng + self.max_lng) / 2.0
        };
        [
            center_lng,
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
    /// DPI（每英寸点数），默认 300，影响打印输出精度。
    pub dpi: u32,
    /// 比例尺分母（如 1000000 = 1:100万），由比例尺控件算出。
    pub scale_denominator: Option<u64>,
    /// 坐标系，目前固定 Web 墨卡托（EPSG:3857），将来可能支持地理坐标 EPSG:4326。
    pub crs: String,
    /// 输出格式：PNG / SVG / PDF（目前只做 PNG+SVG，PDF 远期）
    pub output_format: String,
}

impl Default for ExportConfig {
    fn default() -> Self {
        ExportConfig {
            width: 1024,
            height: 1024,
            include_vector: true,
            include_geojson: true,
            dpi: 300,
            scale_denominator: None,
            crs: "EPSG:3857".to_string(),
            output_format: "PNG".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bbox_spans_and_center() {
        let b = Bbox::new(10.0, 20.0, 30.0, 40.0).expect("合法bbox");
        assert!((b.lng_span() - 20.0).abs() < 1e-9);
        assert!((b.lat_span() - 20.0).abs() < 1e-9);
        assert_eq!(b.center(), [20.0, 30.0]);
    }

    #[test]
    fn feature_kind_default_is_normal() {
        assert_eq!(FeatureKind::default(), FeatureKind::Normal);
    }

    // ========== Bug 2: Bbox::center 跨日界线测试 ==========

    #[test]
    fn bbox_center_crosses_date_line_near_180() {
        // min_lng=170, max_lng=-170，跨度20度，中心应在180°（或-180°）
        let b = Bbox::new(170.0, 25.0, -170.0, 30.0).expect("合法bbox");
        let center = b.center();
        // 中心经度应为180.0或-180.0（两者在地理上等价）
        assert!((center[0] - 180.0).abs() < 1e-9 || (center[0] - (-180.0)).abs() < 1e-9,
            "跨日界线 bbox [170, -170] 中心应为180或-180，实际: {}", center[0]);
        assert!((center[1] - 27.5).abs() < 1e-9, "纬度中心应为27.5");
    }

    #[test]
    fn bbox_center_crosses_date_line_90() {
        // min_lng=90, max_lng=-90，跨度180度，中心应在180°（或-180°）
        let b = Bbox::new(90.0, -10.0, -90.0, 10.0).expect("合法bbox");
        let center = b.center();
        assert!((center[0] - 180.0).abs() < 1e-9 || (center[0] - (-180.0)).abs() < 1e-9,
            "跨日界线 bbox [90, -90] 中心应为180或-180，实际: {}", center[0]);
    }

    #[test]
    fn bbox_center_normal_case() {
        // 不跨日界线，验证原有逻辑不变
        let b = Bbox::new(10.0, 20.0, 30.0, 40.0).expect("合法bbox");
        assert_eq!(b.center(), [20.0, 30.0]);
    }

    #[test]
    fn bbox_center_crosses_date_line_negative() {
        // min_lng=179, max_lng=-179，跨度2度，中心应在180°（或-180°）
        let b = Bbox::new(179.0, 0.0, -179.0, 1.0).expect("合法bbox");
        let center = b.center();
        assert!((center[0] - 180.0).abs() < 1e-9 || (center[0] - (-180.0)).abs() < 1e-9,
            "跨日界线 bbox [179, -179] 中心应为180或-180，实际: {}", center[0]);
    }

    // ========== Bug 3: Bbox::new 校验测试 ==========

    #[test]
    fn bbox_new_normal_construction() {
        let b = Bbox::new(10.0, 20.0, 30.0, 40.0).expect("合法bbox");
        assert_eq!(b.min_lng, 10.0);
        assert_eq!(b.min_lat, 20.0);
        assert_eq!(b.max_lng, 30.0);
        assert_eq!(b.max_lat, 40.0);
    }

    #[test]
    fn bbox_new_lat_reversed_panics() {
        assert!(Bbox::new(10.0, 40.0, 30.0, 20.0).is_err()); // min_lat=40 > max_lat=20
    }

    #[test]
    fn bbox_new_lng_out_of_range_panics() {
        assert!(Bbox::new(190.0, 0.0, 200.0, 10.0).is_err()); // min_lng 超出 [-180, 180]
    }

    #[test]
    fn bbox_new_lat_out_of_range_panics() {
        assert!(Bbox::new(0.0, -100.0, 10.0, -80.0).is_err()); // min_lat 超出 [-90, 90]
    }

    #[test]
    fn bbox_new_nan_panics() {
        assert!(Bbox::new(f64::NAN, 0.0, 10.0, 10.0).is_err());
    }

    #[test]
    fn bbox_new_infinity_panics() {
        assert!(Bbox::new(0.0, 0.0, f64::INFINITY, 10.0).is_err());
    }

    #[test]
    fn bbox_new_crosses_date_line_is_valid() {
        // 跨日界线（min_lng > max_lng）是合法的
        let b = Bbox::new(170.0, 25.0, -170.0, 30.0).expect("合法bbox");
        assert_eq!(b.min_lng, 170.0);
        assert_eq!(b.max_lng, -170.0);
    }

    // ========== TD-15 C10: ExportConfig 新字段默认值测试 ==========

    #[test]
    fn export_config_default_has_new_fields() {
        let cfg = ExportConfig::default();
        assert_eq!(cfg.dpi, 300);
        assert_eq!(cfg.scale_denominator, None);
        assert_eq!(cfg.crs, "EPSG:3857");
        assert_eq!(cfg.output_format, "PNG");
        // 原有字段不变
        assert_eq!(cfg.width, 1024);
        assert_eq!(cfg.height, 1024);
        assert!(cfg.include_vector);
        assert!(cfg.include_geojson);
    }
}
