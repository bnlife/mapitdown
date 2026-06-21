// style.rs — 图层样式系统（阶段6）
// 职责：定义样式结构体、板块默认值、合并逻辑
// 样式按 4 板块 × 4 类型（点/线/面/文本）提供默认值
// 前端通过 Tauri command 查询/覆盖

use serde::{Deserialize, Serialize};

// ============================================================================
// 样式结构体
// ============================================================================

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PointStyle {
    pub color: String,
    pub radius: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LineStyle {
    pub color: String,
    pub width: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct FillStyle {
    pub fill_color: String,
    pub outline_color: String,
    pub outline_width: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub color: String,
    pub font_size: f32,
    pub enabled: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LayerStyle {
    pub point: Option<PointStyle>,
    pub line: Option<LineStyle>,
    pub fill: Option<FillStyle>,
    pub text: Option<TextStyle>,
}

// ============================================================================
// 板块标识
// ============================================================================

#[derive(Copy, Clone)]
enum StyleGroup {
    NaturalEarth,
    Mediterranean,
    Chgis,
    User,
}

fn group_of_layer(_layer_name: &str, source: &str) -> StyleGroup {
    match source {
        "ne" => StyleGroup::NaturalEarth,
        "mediterranean" => StyleGroup::Mediterranean,
        "chgis" => StyleGroup::Chgis,
        _ => StyleGroup::User,
    }
}

// ============================================================================
// 板块默认值
// ============================================================================

// --- Natural Earth ---
// 海岸线蓝、河流蓝、湖泊浅蓝、国家面土色、城市点红

fn default_ne_point() -> PointStyle {
    PointStyle {
        color: "#E04A4A".into(),
        radius: 4.0,
    }
}

fn default_ne_line() -> LineStyle {
    LineStyle {
        color: "#3B7DD8".into(),
        width: 1.5,
    }
}

fn default_ne_fill() -> FillStyle {
    FillStyle {
        fill_color: "#8B7355".into(),
        outline_color: "#5C4A3A".into(),
        outline_width: 1.0,
    }
}

fn default_ne_text() -> TextStyle {
    TextStyle {
        color: "#333333".into(),
        font_size: 12.0,
        enabled: false,
    }
}

// --- Mediterranean (世界地理) ---
// 道路棕色、城墙灰色、运河蓝、政区面土色、城市点橙

fn default_med_point() -> PointStyle {
    PointStyle {
        color: "#D4845A".into(),
        radius: 4.0,
    }
}

fn default_med_line() -> LineStyle {
    LineStyle {
        color: "#8B6914".into(),
        width: 1.5,
    }
}

fn default_med_fill() -> FillStyle {
    FillStyle {
        fill_color: "#A89878".into(),
        outline_color: "#6B5B3E".into(),
        outline_width: 1.0,
    }
}

fn default_med_text() -> TextStyle {
    TextStyle {
        color: "#4A3728".into(),
        font_size: 11.0,
        enabled: false,
    }
}

// --- CHGIS (中国地理) ---
// 府州疆域土黄、县城点深红、河流蓝、治所点紫

fn default_chgis_point() -> PointStyle {
    PointStyle {
        color: "#C0392B".into(),
        radius: 3.5,
    }
}

fn default_chgis_line() -> LineStyle {
    LineStyle {
        color: "#2E86C1".into(),
        width: 1.2,
    }
}

fn default_chgis_fill() -> FillStyle {
    FillStyle {
        fill_color: "#D4C5A9".into(),
        outline_color: "#8C7853".into(),
        outline_width: 1.0,
    }
}

fn default_chgis_text() -> TextStyle {
    TextStyle {
        color: "#2C2C2C".into(),
        font_size: 11.0,
        enabled: false,
    }
}

// --- User (用户图层) ---
// 中性灰系列，不抢眼

fn default_user_point() -> PointStyle {
    PointStyle {
        color: "#7F8C8D".into(),
        radius: 4.0,
    }
}

fn default_user_line() -> LineStyle {
    LineStyle {
        color: "#95A5A6".into(),
        width: 1.5,
    }
}

fn default_user_fill() -> FillStyle {
    FillStyle {
        fill_color: "#BDC3C7".into(),
        outline_color: "#7F8C8D".into(),
        outline_width: 1.0,
    }
}

fn default_user_text() -> TextStyle {
    TextStyle {
        color: "#2C3E50".into(),
        font_size: 12.0,
        enabled: false,
    }
}

// ============================================================================
// 按板块分发默认值
// ============================================================================

fn default_point(group: StyleGroup) -> PointStyle {
    match group {
        StyleGroup::NaturalEarth => default_ne_point(),
        StyleGroup::Mediterranean => default_med_point(),
        StyleGroup::Chgis => default_chgis_point(),
        StyleGroup::User => default_user_point(),
    }
}

fn default_line(group: StyleGroup) -> LineStyle {
    match group {
        StyleGroup::NaturalEarth => default_ne_line(),
        StyleGroup::Mediterranean => default_med_line(),
        StyleGroup::Chgis => default_chgis_line(),
        StyleGroup::User => default_user_line(),
    }
}

fn default_fill(group: StyleGroup) -> FillStyle {
    match group {
        StyleGroup::NaturalEarth => default_ne_fill(),
        StyleGroup::Mediterranean => default_med_fill(),
        StyleGroup::Chgis => default_chgis_fill(),
        StyleGroup::User => default_user_fill(),
    }
}

fn default_text(group: StyleGroup) -> TextStyle {
    match group {
        StyleGroup::NaturalEarth => default_ne_text(),
        StyleGroup::Mediterranean => default_med_text(),
        StyleGroup::Chgis => default_chgis_text(),
        StyleGroup::User => default_user_text(),
    }
}

// ============================================================================
// 公开接口
// ============================================================================

/// 查询指定板块/几何类型的默认样式。
/// geometry_type: "Point" / "LineString" / "Polygon"（Rust Geometry 枚举变体名）
pub fn default_style(source: &str, _layer_name: &str, geometry_type: &str) -> LayerStyle {
    let group = group_of_layer(_layer_name, source);
    match geometry_type {
        "Point" => LayerStyle {
            point: Some(default_point(group)),
            line: None,
            fill: None,
            text: Some(default_text(group)),
        },
        "LineString" => LayerStyle {
            point: None,
            line: Some(default_line(group)),
            fill: None,
            text: None,
        },
        "Polygon" => LayerStyle {
            point: None,
            line: None,
            fill: Some(default_fill(group)),
            text: Some(default_text(group)),
        },
        _ => LayerStyle {
            point: None,
            line: None,
            fill: None,
            text: None,
        },
    }
}

/// 合并默认 + 用户覆盖，override 字段非 None 时胜出。
pub fn merge_style(default: &LayerStyle, override_: &LayerStyle) -> LayerStyle {
    LayerStyle {
        point: override_.point.clone().or_else(|| default.point.clone()),
        line: override_.line.clone().or_else(|| default.line.clone()),
        fill: override_.fill.clone().or_else(|| default.fill.clone()),
        text: override_.text.clone().or_else(|| default.text.clone()),
    }
}

/// config 中 layer_styles 的 key 格式。
pub fn style_key(source: &str, layer_name: &str) -> String {
    format!("{}:{}", source, layer_name)
}

// ============================================================================
// 单元测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_style_point() {
        let s = default_style("ne", "populated_places", "Point");
        assert!(s.point.is_some());
        assert!(s.text.is_some()); // 点有文本标签
        assert!(s.line.is_none());
        assert!(s.fill.is_none());
    }

    #[test]
    fn test_default_style_line_no_text() {
        let s = default_style("ne", "coastline", "LineString");
        assert!(s.line.is_some());
        assert!(s.text.is_none()); // 线不标注文本
    }

    #[test]
    fn test_default_style_polygon() {
        let s = default_style("chgis", "prefectures", "Polygon");
        assert!(s.fill.is_some());
        assert!(s.text.is_some()); // 面有文本标签
    }

    #[test]
    fn test_merge_override_wins() {
        let default = default_style("ne", "populated_places", "Point");
        let mut override_ = LayerStyle {
            point: None,
            line: None,
            fill: None,
            text: None,
        };
        override_.point = Some(PointStyle {
            color: "#FF0000".into(),
            radius: 8.0,
        });
        let merged = merge_style(&default, &override_);
        assert_eq!(merged.point.as_ref().unwrap().color, "#FF0000"); // override 赢
        assert_eq!(merged.text, default.text); // override 没覆盖的用默认
    }

    #[test]
    fn test_merge_no_override() {
        let default = default_style("ne", "coastline", "LineString");
        let override_ = LayerStyle {
            point: None,
            line: None,
            fill: None,
            text: None,
        };
        let merged = merge_style(&default, &override_);
        assert_eq!(merged, default); // 全 None override = 用默认
    }

    #[test]
    fn test_group_by_source() {
        // 不同板块同名图层用各自板块默认
        let ne_style = default_style("ne", "urban_areas", "Polygon");
        let med_style = default_style("mediterranean", "urban_areas", "Polygon");
        // 两个都是面，但颜色应该不同（不同板块默认色）
        assert_ne!(
            ne_style.fill.unwrap().fill_color,
            med_style.fill.unwrap().fill_color
        );
    }

    #[test]
    fn test_unknown_geometry_returns_empty() {
        let s = default_style("ne", "coastline", "MultiPoint");
        assert!(s.point.is_none());
        assert!(s.line.is_none());
        assert!(s.fill.is_none());
        assert!(s.text.is_none());
    }

    #[test]
    fn test_unknown_source_uses_user_defaults() {
        let s = default_style("unknown", "foo", "Point");
        // 应回退到 User 板块默认
        let user_s = default_style("user", "foo", "Point");
        assert_eq!(s, user_s);
    }

    #[test]
    fn test_style_key_format() {
        assert_eq!(style_key("ne", "coastline"), "ne:coastline");
        assert_eq!(style_key("chgis", "prefectures"), "chgis:prefectures");
    }
}
