// geom.rs — 几何翻译与坐标换算（阶段3，纯逻辑层）
// 职责：GeoJSON ↔ Feature 双向翻译 + 坐标换算纯函数。
// 全部纯函数，无 IO、无网络，便于单元测试。
//
// 分块：
//   §1  坐标换算：经纬度 ↔ Web 墨卡托 ↔ 瓦片编号
//   §2  距离与面积：Haversine、bbox 面积
//   §3  NE 精度自适应（D3）
//   §4  时期容差过滤（D2）
//   §5  GeoJSON → Feature（正向）
//   §6  Feature → GeoJSON（反向，D5 必须）
//   §7  日期变更线探测（阶段3 只探测，不切分）
//
// 数学常量与公式来源：Web 墨卡托（EPSG:3857）标准、Haversine 公式。

use crate::models::{Coord, Feature, FeatureKind, Geometry, LineString, Polygon};
use geojson::{Geometry as GeoJsonGeometry, Value as GeoJsonValue};
use geojson::feature::Id as GeoJsonId;

// ============================================================================
// §1 坐标换算
// ============================================================================

/// Web 墨卡托的有效纬度上下限（约 ±85.05113°）。
/// 超出此范围的纬度投影到无穷大，地图无法表示——返回 Err 让调用方决定怎么办。
const MAX_WEB_MERCATOR_LAT: f64 = 85.05112878;

/// 瓦片每边像素数（业界标准）。阶段3 暂未使用，阶段6 导出拼底图时用。
#[allow(dead_code)]
pub const TILE_SIZE: f64 = 256.0;

/// 地球周长（米），赤道一圈。Haversine 用。
const EARTH_RADIUS_M: f64 = 6_371_000.0;

/// 经纬度 → Web 墨卡托平面坐标 [x, y]，单位米。
/// x = 半径 * 弧度经度；y = 半径 * ln(tan(π/4 + 弧度纬度/2))。
///
/// 纬度越界（>|85.05°|）返回 Err（防止投影到无穷大算出垃圾值）。
pub fn lng_lat_to_web_mercator(lng: f64, lat: f64) -> Result<[f64; 2], String> {
    if lat.abs() > MAX_WEB_MERCATOR_LAT {
        return Err(format!(
            "纬度 {}° 超出 Web 墨卡托上限 ±{}°，无法投影",
            lat, MAX_WEB_MERCATOR_LAT
        ));
    }
    let x = EARTH_RADIUS_M * lng.to_radians();
    let y = EARTH_RADIUS_M * (std::f64::consts::FRAC_PI_4 + lat.to_radians() / 2.0).tan().ln();
    Ok([x, y])
}

/// Web 墨卡托平面坐标 [x, y]（米）→ 经纬度 [lng, lat]。
/// 是 lng_lat_to_web_mercator 的精确反函数。
pub fn web_mercator_to_lng_lat(x: f64, y: f64) -> [f64; 2] {
    let lng = (x / EARTH_RADIUS_M).to_degrees();
    let lat = (2.0 * (y / EARTH_RADIUS_M).exp().atan() - std::f64::consts::FRAC_PI_2).to_degrees();
    [lng, lat]
}

/// 经纬度 → 瓦片编号 (z 层的 x, y)。
/// 公式（业界标准 OSM 算法）：
///   n = 2^z
///   x = floor((lng + 180) / 360 * n)
///   y = floor((1 - asinh(tan(lat)) / π) / 2 * n)
/// 纬度越界返回 Err。
pub fn lng_lat_to_tile(lng: f64, lat: f64, z: u32) -> Result<(u32, u32), String> {
    if lat.abs() > MAX_WEB_MERCATOR_LAT {
        return Err(format!(
            "纬度 {}° 超出瓦片算法上限 ±{}°",
            lat, MAX_WEB_MERCATOR_LAT
        ));
    }
    let n = 2f64.powi(z as i32);
    let x = ((lng + 180.0) / 360.0 * n).floor() as u32;
    let lat_rad = lat.to_radians();
    let y = ((1.0 - lat_rad.tan().asinh() / std::f64::consts::PI) / 2.0 * n).floor() as u32;
    // 钳制到合法范围（边界 lng=180 等会让 floor 算出 n，越界）
    let x = x.min(n as u32 - 1);
    let y = y.min(n as u32 - 1);
    Ok((x, y))
}

/// 瓦片编号 (z 层的 x, y) → 该瓦片左上角的经纬度 [lng, lat]。
/// 公式（OSM Slippy map tilenames）：
///   lng = x / 2^z * 360 − 180
///   n   = π − 2π·y / 2^z
///   lat = atan(sinh(n))   ← 注意是 atan(sinh)，不是 atanh(sin)
pub fn tile_to_lng_lat(x: u32, y: u32, z: u32) -> [f64; 2] {
    let n = 2f64.powi(z as i32);
    let lng = x as f64 / n * 360.0 - 180.0;
    let merc_n = std::f64::consts::PI * (1.0 - 2.0 * y as f64 / n);
    let lat = merc_n.sinh().atan().to_degrees();
    [lng, lat]
}

// ============================================================================
// §2 距离与面积
// ============================================================================

/// 两点间球面距离（米），Haversine 公式。
/// 假设地球为半径 6371km 的正球体（地图工具精度足够）。
pub fn haversine(a: Coord, b: Coord) -> f64 {
    let [lng1, lat1] = a;
    let [lng2, lat2] = b;
    let lat1r = lat1.to_radians();
    let lat2r = lat2.to_radians();
    let dlat = (lat2 - lat1).to_radians();
    let dlng = (lng2 - lng1).to_radians();
    let h = (dlat / 2.0).sin().powi(2)
        + lat1r.cos() * lat2r.cos() * (dlng / 2.0).sin().powi(2);
    let c = 2.0 * h.sqrt().asin();
    EARTH_RADIUS_M * c
}

/// bbox 横向中纬度圈上的东西跨度（米）。
/// 用 bbox 中心纬度算大圆周长，取东西经度差占比。
/// 用于 D3 精度自适应的"宽度"判定。
pub fn bbox_width_meters(bbox: &crate::models::Bbox) -> f64 {
    let center_lat = (bbox.min_lat + bbox.max_lat) / 2.0;
    let center_latr = center_lat.to_radians();
    // 该纬度圈周长 = 2πR·cos(lat)
    let circumference = 2.0 * std::f64::consts::PI * EARTH_RADIUS_M * center_latr.cos();
    circumference * (bbox.lng_span() / 360.0).abs()
}

/// 三维笛卡尔坐标辅助类型（球面上的单位向量）。
type Vec3 = [f64; 3];

/// 将经纬度坐标转换为单位球面上的三维笛卡尔坐标。
fn to_3d(coord: Coord) -> Vec3 {
    let lng = coord[0].to_radians();
    let lat = coord[1].to_radians();
    [
        lat.cos() * lng.cos(),
        lat.cos() * lng.sin(),
        lat.sin(),
    ]
}

fn cross3(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot3(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// 球面多边形面积（平方米）。
///
/// 算法：球面 excess 公式。对简单多边形的每个顶点计算内角，
/// 面积 = R² × (Σ 内角 − (n−2)π)。
///
/// 输入：顶点坐标数组（按顺序，首尾不必重复）。
/// 要求至少 3 个点，不足返回 0.0。
/// 假设地球为半径 6371km 的正球体。
/// 适用简单多边形（无自交）。
pub fn polygon_area_spherical(ring: &[Coord]) -> f64 {
    let n = ring.len();
    if n < 3 {
        return 0.0;
    }

    let vertices: Vec<Vec3> = ring.iter().map(|c| to_3d(*c)).collect();
    let pi = std::f64::consts::PI;
    let mut angle_sum = 0.0;

    for i in 0..n {
        let prev = vertices[(i + n - 1) % n];
        let curr = vertices[i];
        let next = vertices[(i + 1) % n];

        // 法向量：大圆平面的法线
        let n1 = cross3(prev, curr); // 过 prev–curr 的大圆平面法线
        let n2 = cross3(curr, next); // 过 curr–next 的大圆平面法线

        let len1 = dot3(n1, n1).sqrt(); // = sin(angle between prev and curr)
        let len2 = dot3(n2, n2).sqrt(); // = sin(angle between curr and next)

        if len1 < 1e-15 || len2 < 1e-15 {
            // 退化情况（相邻点重合或对跖点），跳过该角
            continue;
        }

        let cos_angle = dot3(n1, n2) / (len1 * len2);
        // 钳制到 [-1, 1] 防止 acos 的域外误差
        let cos_angle = cos_angle.clamp(-1.0, 1.0);
        let sin_angle = dot3(cross3(n1, n2), curr) / (len1 * len2);
        let sin_angle = sin_angle.clamp(-1.0, 1.0);

        angle_sum += sin_angle.atan2(cos_angle);
    }

    let excess = angle_sum - (n as f64 - 2.0) * pi;
    EARTH_RADIUS_M * EARTH_RADIUS_M * excess.abs()
}

/// bbox 球面面积（平方米）。
///
/// 东西宽度用 `bbox_width_meters`（中纬度圈上的弧长），
/// 南北高度用 Haversine 计算 bbox 左上到左下的距离。
/// 返回两者之积。
/// 支持跨日界线 bbox（min_lng > max_lng）。
pub fn bbox_area_spherical(bbox: &crate::models::Bbox) -> f64 {
    let width = bbox_width_meters(bbox);
    // 高度：沿同一条经度线，从 max_lat 到 min_lat 的距离
    let left_lng = bbox.min_lng;
    let height = haversine([left_lng, bbox.max_lat], [left_lng, bbox.min_lat]);
    width * height
}

// ============================================================================
// §3 NE 精度自适应（D3）
// ============================================================================

/// NE 自然地球数据的精度档位。按 bbox 宽度选（备忘既定规则）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeResolution {
    /// 高精度（<2000km）
    M10,
    /// 中精度（2000–5000km）
    M50,
    /// 低精度（>5000km）
    M110,
}

impl NeResolution {
    /// 转成 Natural Earth 数据集的 scale 值（10 / 50 / 110）。
    pub fn scale(self) -> u32 {
        match self {
            NeResolution::M10 => 10,
            NeResolution::M50 => 50,
            NeResolution::M110 => 110,
        }
    }

    /// 文件名片段（如 "ne_10m_coastline"）。
    pub fn name_fragment(self) -> &'static str {
        match self {
            NeResolution::M10 => "10m",
            NeResolution::M50 => "50m",
            NeResolution::M110 => "110m",
        }
    }
}

/// 按 bbox 宽度选 NE 精度（D3 规则）。
/// - <2000km → 10m
/// - 2000–5000km → 50m
/// - >5000km → 110m
pub fn ne_resolution_for_bbox(bbox: &crate::models::Bbox) -> NeResolution {
    let width_m = bbox_width_meters(bbox);
    let width_km = width_m / 1000.0;
    if width_km < 2000.0 {
        NeResolution::M10
    } else if width_km <= 5000.0 {
        NeResolution::M50
    } else {
        NeResolution::M110
    }
}

// ============================================================================
// §4 时期容差过滤（D2）
// ============================================================================

/// 时期容差：±200 年（备忘既定，适用于 CHGIS/AWMC/DARMC）。
const PERIOD_TOLERANCE_YEARS: i64 = 200;

/// 从 Feature 的 properties 里取一个整数字段（年份）。
/// 支持 i64/i32/f64/字符串数字。取不到或解析失败返回 None。
fn extract_year(properties: &serde_json::Value, key: &str) -> Option<i64> {
    match properties.get(key) {
        Some(serde_json::Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(serde_json::Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// 判断一个要素是否落在目标年份的容差窗口内（单边容差，符合备忘"±200年"直觉）。
/// `target_year` 是用户选的年份。
///
/// 语义：目标年只要落在 [要素起 − tol, 要素止 + tol] 就算命中。
///   - 有起止：[start − tol, end + tol] 含 target？
///   - 只有起：[start − tol, start + tol]（把单点当瞬时事件）
///   - 只有止：[end − tol, end + tol]
///   - 都没有：视为"无时期信息"，保守保留（true）
///
/// 注意：不采用"区间交集"（那会双重放宽容差）。这里容差只放要素侧。
pub fn feature_in_period(
    feature: &Feature,
    target_year: i64,
    start_key: &str,
    end_key: &str,
) -> bool {
    let start = extract_year(&feature.properties, start_key);
    let end = extract_year(&feature.properties, end_key);
    match (start, end) {
        (Some(s), Some(e)) => {
            let lo = s - PERIOD_TOLERANCE_YEARS;
            let hi = e + PERIOD_TOLERANCE_YEARS;
            lo <= target_year && target_year <= hi
        }
        (Some(s), None) => (s - target_year).abs() <= PERIOD_TOLERANCE_YEARS,
        (None, Some(e)) => (e - target_year).abs() <= PERIOD_TOLERANCE_YEARS,
        (None, None) => true, // 无时期信息，保守保留
    }
}

// ============================================================================
// §5 GeoJSON → Feature（正向）
// ============================================================================

/// 把一个 GeoJSON 几何对象翻译成本项目的 Geometry。
/// 不支持的几何类型返回 Err。
pub fn geojson_geom_to_geometry(g: &GeoJsonGeometry) -> Result<Geometry, String> {
    match &g.value {
        GeoJsonValue::Point(c) => {
            let c = parse_position(c)?;
            Ok(Geometry::Point(c))
        }
        GeoJsonValue::MultiPoint(positions) => {
            let pts = parse_positions(positions)?;
            Ok(Geometry::MultiPoint(pts))
        }
        GeoJsonValue::LineString(positions) => {
            let ls = parse_positions(positions)?;
            Ok(Geometry::LineString(ls))
        }
        GeoJsonValue::MultiLineString(list) => {
            let mut lines = Vec::with_capacity(list.len());
            for positions in list {
                lines.push(parse_positions(positions)?);
            }
            Ok(Geometry::MultiLineString(lines))
        }
        GeoJsonValue::Polygon(rings) => {
            let poly = parse_polygon(rings)?;
            Ok(Geometry::Polygon(poly))
        }
        GeoJsonValue::MultiPolygon(polygons) => {
            let mut result = Vec::with_capacity(polygons.len());
            for rings in polygons {
                result.push(parse_polygon(rings)?);
            }
            Ok(Geometry::MultiPolygon(result))
        }
        GeoJsonValue::GeometryCollection(_) => {
            Err("不支持 GeometryCollection".to_string())
        }
    }
}

/// 解析单个坐标分量。
/// 仅取前两位（经度、纬度）；GeoJSON 允许的第三维（高程 `[lng, lat, alt]`）
/// 及更高维本阶段一律忽略——本项目的几何模型 Coord = [f64; 2] 不存高程。
/// 历史地名点、疆域多边形均无需高程，阶段3-4 不扩展 Coord。
fn parse_position(c: &[f64]) -> Result<Coord, String> {
    if c.len() < 2 {
        return Err(format!("坐标分量不足：{:?}", c));
    }
    Ok([c[0], c[1]])
}

fn parse_positions(positions: &[Vec<f64>]) -> Result<LineString, String> {
    // 闭包内 deref coercion：iter 拿到 &Vec<f64>，传给 &[f64] 的 parse_position 会自动转。
    // 不能直接 .map(parse_position) ——函数指针要求类型严格匹配，不触发 coercion。
    positions.iter().map(|p| parse_position(p)).collect()
}

fn parse_polygon(rings: &[Vec<Vec<f64>>]) -> Result<Polygon, String> {
    if rings.is_empty() {
        return Err("Polygon 至少需要外环".to_string());
    }
    let exterior = parse_positions(&rings[0])?;
    let interiors = rings[1..]
        .iter()
        .map(|r| parse_positions(r))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Polygon {
        exterior,
        interiors,
    })
}

/// geojson::Id → Option<serde_json::Value>
fn geojson_id_to_value(id: Option<GeoJsonId>) -> Option<serde_json::Value> {
    match id {
        Some(GeoJsonId::String(s)) => Some(serde_json::Value::String(s)),
        Some(GeoJsonId::Number(n)) => Some(serde_json::Value::Number(n)),
        None => None,
    }
}

/// Option<serde_json::Value> → Option<geojson::Id>
fn value_to_geojson_id(val: Option<serde_json::Value>) -> Option<GeoJsonId> {
    match val {
        Some(serde_json::Value::String(s)) => Some(GeoJsonId::String(s)),
        Some(serde_json::Value::Number(n)) => Some(GeoJsonId::Number(n)),
        _ => None,
    }
}

/// 把一个 geojson::Feature 翻译成本项目的 Feature。
/// 读取 properties 中的 `_feature_kind` 字段还原 kind（C8 修复）：
/// - "Territory" → FeatureKind::Territory
/// - 其他或不存在 → FeatureKind::Normal
pub fn geojson_feature_to_feature(
    gf: &geojson::Feature,
) -> Result<Feature, String> {
    let geometry = gf
        .geometry
        .as_ref()
        .ok_or_else(|| "Feature 缺少 geometry".to_string())?;
    let geometry = geojson_geom_to_geometry(geometry)?;
    // geojson 0.24 的 properties 是 Option<Map>，转成本项目的 Value
    let properties = match &gf.properties {
        Some(map) => serde_json::Value::Object(map.clone()),
        None => serde_json::Value::Null,
    };
    // C8: 从 properties 还原 _feature_kind（写入侧在 feature_to_geojson_feature）
    let kind = match gf.properties.as_ref().and_then(|m| m.get("_feature_kind")) {
        Some(serde_json::Value::String(s)) if s == "Territory" => FeatureKind::Territory,
        _ => FeatureKind::Normal,
    };
    Ok(Feature {
        geometry,
        properties,
        kind,
        id: geojson_id_to_value(gf.id.clone()),
    })
}

// ============================================================================
// §6 Feature → GeoJSON（反向，D5 必须）
// ============================================================================

/// 本项目 Geometry → GeoJSON 几何对象。
pub fn geometry_to_geojson_geom(g: &Geometry) -> GeoJsonGeometry {
    let value = match g {
        Geometry::Point(c) => GeoJsonValue::Point(c.to_vec()),
        Geometry::MultiPoint(pts) => {
            GeoJsonValue::MultiPoint(pts.iter().map(|c| c.to_vec()).collect())
        }
        Geometry::LineString(ls) => {
            GeoJsonValue::LineString(ls.iter().map(|c| c.to_vec()).collect())
        }
        Geometry::MultiLineString(lines) => GeoJsonValue::MultiLineString(
            lines
                .iter()
                .map(|ls| ls.iter().map(|c| c.to_vec()).collect())
                .collect(),
        ),
        Geometry::Polygon(p) => {
            let mut rings = Vec::with_capacity(1 + p.interiors.len());
            rings.push(p.exterior.iter().map(|c| c.to_vec()).collect());
            for interior in &p.interiors {
                rings.push(interior.iter().map(|c| c.to_vec()).collect());
            }
            GeoJsonValue::Polygon(rings)
        }
        Geometry::MultiPolygon(polys) => GeoJsonValue::MultiPolygon(
            polys
                .iter()
                .map(|p| {
                    let mut rings = Vec::with_capacity(1 + p.interiors.len());
                    rings.push(p.exterior.iter().map(|c| c.to_vec()).collect());
                    for interior in &p.interiors {
                        rings.push(interior.iter().map(|c| c.to_vec()).collect());
                    }
                    rings
                })
                .collect(),
        ),
    };
    GeoJsonGeometry::new(value)
}

/// 本项目 Feature → geojson::Feature（可序列化为 GeoJSON 文本）。
/// 注意：kind 不属于 GeoJSON 标准字段，存进 properties 的 `_feature_kind`；
/// 反向翻译时由 geojson_feature_to_feature 自动还原（C8 修复）。
/// 非 Object 的 properties 统一当空处理，不再包装（C9 修复）。
pub fn feature_to_geojson_feature(f: &Feature) -> geojson::Feature {
    let mut gf = geojson::Feature {
        bbox: None,
        geometry: Some(geometry_to_geojson_geom(&f.geometry)),
        id: value_to_geojson_id(f.id.clone()),
        properties: None,
        foreign_members: None,
    };
    // properties 原样放回；kind 作为内部标记附加，便于人工排查。
    // C9: 非 Object 的 properties（数字、字符串、数组、布尔）统一当空 Map，
    // 不再包 {value:...}，避免生成非标准 GeoJSON。
    let mut props = match &f.properties {
        serde_json::Value::Object(m) => m.clone(),
        _ => serde_json::Map::new(),
    };
    let kind_str = match f.kind {
        FeatureKind::Normal => "Normal",
        FeatureKind::Territory => "Territory",
    };
    props.insert("_feature_kind".to_string(), serde_json::Value::String(kind_str.to_string()));
    gf.properties = Some(props);
    gf
}

// ============================================================================
// §7 日期变更线探测（阶段3 只探测，不切分）
// ============================================================================

/// 检测一个坐标序列是否疑似跨越国际日期变更线（±180°）。
/// 判据：相邻两点经度差的绝对值 > 180°。
///
/// 适用前提：经度已规范化到 [-180, 180]。在此前提下，相邻点经度突变 > 180°
/// 只可能是跨了日期变更线（走了短路径），正常相邻点不会跨半个地球。
///
/// 已知误报场景：若数据未经规范化（unwrap 到 [-360, 360]）或存在"绕远路"
/// 表示（如 -170 → +170 实际是绕 0° 经线走长路径而非跨日界线），
/// 本函数会误判。GeoJSON 标准数据不会出现这种表示，故本阶段不处理。
///
/// 用途：阶段4 接 NE 全球数据时，渲染前先探测；真要切分留到阶段5 渲染处理。
/// 返回 true 不代表一定出错，只是提醒"这里可能需要特殊处理"。
pub fn crosses_date_line(line: &LineString) -> bool {
    for w in line.windows(2) {
        let d = (w[1][0] - w[0][0]).abs();
        if d > 180.0 {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Bbox;

    // ---- §1 坐标换算 ----

    #[test]
    fn web_mercator_roundtrip_at_equator() {
        // 经度 0、纬度 0 → (0, 0)，再回来应该还是 (0, 0)
        let [x, y] = lng_lat_to_web_mercator(0.0, 0.0).unwrap();
        assert!(x.abs() < 1e-6, "赤道经度0 x 应≈0，实际 {}", x);
        assert!(y.abs() < 1e-6, "赤道纬度0 y 应≈0，实际 {}", y);
        let [lng, lat] = web_mercator_to_lng_lat(x, y);
        assert!((lng - 0.0).abs() < 1e-6);
        assert!((lat - 0.0).abs() < 1e-6);
    }

    #[test]
    fn web_mercator_roundtrip_madrid() {
        // 马德里 [-3.7, 40.4]，往返应一致
        let lng = -3.7;
        let lat = 40.4;
        let [x, y] = lng_lat_to_web_mercator(lng, lat).unwrap();
        let [lng2, lat2] = web_mercator_to_lng_lat(x, y);
        assert!((lng - lng2).abs() < 1e-6, "经度往返不一致 {} vs {}", lng, lng2);
        assert!((lat - lat2).abs() < 1e-6, "纬度往返不一致 {} vs {}", lat, lat2);
    }

    #[test]
    fn web_mercator_rejects_pole_latitude() {
        // 纬度 89° 越界应报错（防无穷大投影）
        assert!(lng_lat_to_web_mercator(0.0, 89.0).is_err());
        assert!(lng_lat_to_web_mercator(0.0, -89.0).is_err());
        // 边界 ±85.05 应通过
        assert!(lng_lat_to_web_mercator(0.0, MAX_WEB_MERCATOR_LAT).is_ok());
        assert!(lng_lat_to_web_mercator(0.0, -MAX_WEB_MERCATOR_LAT).is_ok());
    }

    #[test]
    fn tile_origin_is_top_left_neg180_85() {
        // z=1 时瓦片 (0,0) 左上角应≈[-180, ~85.05]（北半球顶部、国际日期线西侧）
        let [lng, lat] = tile_to_lng_lat(0, 0, 1);
        assert!((lng - (-180.0)).abs() < 1e-6, "瓦片左上经度应-180，实际 {}", lng);
        assert!((lat - MAX_WEB_MERCATOR_LAT).abs() < 1e-3, "瓦片左上纬度应≈85.05，实际 {}", lat);
    }

    #[test]
    fn tile_lng_lat_roundtrip_at_athens() {
        // 雅典 [23.7, 37.9]，z=5。瓦片编号往返（取瓦片左上角，会有瓦片级误差，但应同瓦片）
        let (x, y) = lng_lat_to_tile(23.7, 37.9, 5).unwrap();
        let [lng2, lat2] = tile_to_lng_lat(x, y, 5);
        // 该点应在 (x,y) 瓦片范围内：经度 >= 瓦片左、纬度 <= 瓦片上
        let next_lng = tile_to_lng_lat(x + 1, y, 5)[0];
        let next_lat = tile_to_lng_lat(x, y + 1, 5)[1];
        assert!(lng2 <= 23.7 && 23.7 < next_lng, "经度未落在预期瓦片内");
        assert!(next_lat <= 37.9 && 37.9 <= lat2, "纬度未落在预期瓦片内");
    }

    // ---- §2 距离面积 ----

    #[test]
    fn haversine_paris_to_london() {
        // 巴黎 [2.35, 48.86] → 伦敦 [-0.13, 51.51]，实际约 343km
        let d = haversine([2.35, 48.86], [-0.13, 51.51]);
        let km = d / 1000.0;
        assert!(km > 330.0 && km < 360.0, "巴黎-伦敦距离应≈343km，实际 {}km", km);
    }

    #[test]
    fn bbox_width_roughly_matches_known_spans() {
        // bbox 跨 10° 经度在中纬度（纬度45°），宽度约 786km
        // 周长 = 2πR cos(45°) ≈ 28358km；10/360 * 周长 ≈ 787km
        let b = Bbox::new(0.0, 40.0, 10.0, 50.0).expect("合法bbox");
        let km = bbox_width_meters(&b) / 1000.0;
        assert!(km > 750.0 && km < 820.0, "10°@45°N 宽度应≈787km，实际 {}km", km);
    }

    // ---- §2 球面多边形面积 ----

    #[test]
    fn polygon_area_spherical_octant() {
        // 球面八分体三角形：(0°,0°), (90°,0°), (0°,90°)
        // 理论面积 = (1/8) × 4πR² = πR²/2 ≈ 6.346×10¹³ m²
        let ring: Vec<Coord> = vec![[0.0, 0.0], [90.0, 0.0], [0.0, 90.0]];
        let area = polygon_area_spherical(&ring);
        let expected = std::f64::consts::PI * EARTH_RADIUS_M * EARTH_RADIUS_M / 2.0;
        let rel_err = ((area - expected) / expected).abs();
        assert!(
            rel_err < 0.01,
            "八分体三角形面积应≈πR²/2（相对误差<1%），实际相对误差 {}",
            rel_err
        );
    }

    #[test]
    fn polygon_area_spherical_hemisphere() {
        // 半球（赤道上的三个点 + 一个北极点构成四边形）
        // (0°,0°), (120°,0°), (-120°,0°), (0°,90°) → 面积 = 2πR²
        // 简化：用赤道上三个等距点构成的三角形，面积 = 2πR²（球面三角形占半球）
        // (0°,0°), (120°,0°), (240°,0°) 在赤道上退化为线
        // 改用 (0°,0°), (180°,0°), (0°,90°) → 半球的一半 = πR²
        let ring: Vec<Coord> = vec![[0.0, 0.0], [180.0, 0.0], [0.0, 90.0]];
        let area = polygon_area_spherical(&ring);
        let expected = std::f64::consts::PI * EARTH_RADIUS_M * EARTH_RADIUS_M;
        let rel_err = ((area - expected) / expected).abs();
        assert!(
            rel_err < 0.02,
            "半球三角形面积应≈πR²（相对误差<2%），实际相对误差 {}",
            rel_err
        );
    }

    #[test]
    fn polygon_area_spherical_small_polygon() {
        // 1°×1° 正方形（赤道附近），面积 ≈ (111km)² ≈ 1.23×10¹⁰ m²
        let ring: Vec<Coord> = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let area = polygon_area_spherical(&ring);
        let km2 = area / 1e6;
        assert!(
            km2 > 12200.0 && km2 < 12500.0,
            "1°×1° 面积应≈12300km²，实际 {}km²",
            km2
        );
    }

    #[test]
    fn polygon_area_spherical_degenerate() {
        // 不足 3 点应返回 0
        assert_eq!(polygon_area_spherical(&[]), 0.0);
        assert_eq!(polygon_area_spherical(&[[0.0, 0.0]]), 0.0);
        assert_eq!(polygon_area_spherical(&[[0.0, 0.0], [1.0, 1.0]]), 0.0);
    }

    // ---- §2 bbox 球面面积 ----

    #[test]
    fn bbox_area_spherical_normal() {
        // 10°×10° bbox 在赤道附近，面积 ≈ (111km)² × cos(5°) ≈ 1.22×10¹¹ m²
        let b = Bbox::new(0.0, 0.0, 10.0, 10.0).expect("合法bbox");
        let area = bbox_area_spherical(&b);
        let km2 = area / 1e6;
        assert!(
            km2 > 1210000.0 && km2 < 1260000.0,
            "10°×10°@赤道 面积应≈123万km²，实际 {}km²",
            km2
        );
    }

    #[test]
    fn bbox_area_spherical_high_lat() {
        // 同样的 10°×10° 在高纬度，面积应更小（cos(75°) << cos(5°)）
        let equator = Bbox::new(0.0, 0.0, 10.0, 10.0).expect("合法bbox");
        let high_lat = Bbox::new(0.0, 70.0, 10.0, 80.0).expect("合法bbox");
        let area_eq = bbox_area_spherical(&equator);
        let area_hi = bbox_area_spherical(&high_lat);
        assert!(
            area_hi < area_eq * 0.5,
            "高纬度 bbox 面积应明显小于赤道 bbox"
        );
    }

    // ---- §3 NE 精度自适应 ----

    #[test]
    fn ne_resolution_boundaries() {
        // 边界用接近阈值的 bbox 测
        // <2000km → 10m。取一个宽度约 1500km 的 bbox（中纬度约 19°）
        let small = Bbox::new(0.0, 40.0, 19.0, 50.0).expect("合法bbox");
        assert_eq!(ne_resolution_for_bbox(&small), NeResolution::M10);

        // 2000–5000km → 50m。宽度约 3000km（中纬度约 38°）
        let medium = Bbox::new(0.0, 40.0, 38.0, 50.0).expect("合法bbox");
        assert_eq!(ne_resolution_for_bbox(&medium), NeResolution::M50);

        // >5000km → 110m。宽度约 7000km（中纬度约 89°经度，跨多）
        let large = Bbox::new(0.0, 40.0, 100.0, 50.0).expect("合法bbox");
        assert_eq!(ne_resolution_for_bbox(&large), NeResolution::M110);
    }

    #[test]
    fn ne_resolution_scale_and_name() {
        assert_eq!(NeResolution::M10.scale(), 10);
        assert_eq!(NeResolution::M50.name_fragment(), "50m");
    }

    // ---- §4 时期容差 ----

    fn feature_with_props(start: Option<i64>, end: Option<i64>) -> Feature {
        let mut props = serde_json::Map::new();
        if let Some(s) = start {
            props.insert("start".to_string(), serde_json::json!(s));
        }
        if let Some(e) = end {
            props.insert("end".to_string(), serde_json::json!(e));
        }
        Feature {
            geometry: Geometry::Point([0.0, 0.0]),
            properties: serde_json::Value::Object(props),
            kind: FeatureKind::Normal,
            id: None,
        }
    }

    #[test]
    fn period_filter_hit_within_tolerance() {
        // 要素 [公元100, 公元300]，目标公元200，±200年 → 命中
        let f = feature_with_props(Some(100), Some(300));
        assert!(feature_in_period(&f, 200, "start", "end"));
    }

    #[test]
    fn period_filter_hit_at_tolerance_edge() {
        // 要素 [100, 100]，目标 100+200=300，恰在 ±200 边界 → 命中
        let f = feature_with_props(Some(100), Some(100));
        assert!(feature_in_period(&f, 300, "start", "end"));
        // 目标 301 → 超出 → 不命中
        assert!(!feature_in_period(&f, 301, "start", "end"));
    }

    #[test]
    fn period_filter_miss_far_outside() {
        // 要素 [1000, 1100]，目标公元 0 年 → 不命中
        let f = feature_with_props(Some(1000), Some(1100));
        assert!(!feature_in_period(&f, 0, "start", "end"));
    }

    #[test]
    fn period_filter_no_dates_kept() {
        // 无时期信息 → 保守保留
        let f = feature_with_props(None, None);
        assert!(feature_in_period(&f, 2026, "start", "end"));
    }

    #[test]
    fn period_filter_end_only() {
        // 只有止年 end=300（如某遗址"公元300年废弃"，起始未知）。
        // 语义见 feature_in_period 注释：当作 [end-tol, end+tol] 瞬时事件。
        // 目标年命中 [100, 500] → true；目标年 501 超出 → false。
        let f = feature_with_props(None, Some(300));
        assert!(feature_in_period(&f, 100, "start", "end"), "目标100应命中 end-tol");
        assert!(feature_in_period(&f, 500, "start", "end"), "目标500应命中 end+tol");
        assert!(!feature_in_period(&f, 501, "start", "end"), "目标501超出应不命中");
    }

    // ---- §5 §6 GeoJSON 双向翻译 ----

    #[test]
    fn geojson_roundtrip_polygon_with_hole() {
        // 构造一个带洞的多边形 Feature，正向翻译后反向翻译，几何应一致
        let gf: geojson::Feature = serde_json::from_str(
            r#"{
              "type": "Feature",
              "geometry": {
                "type": "Polygon",
                "coordinates": [
                  [[0,0],[0,10],[10,10],[10,0],[0,0]],
                  [[2,2],[2,8],[8,8],[8,2],[2,2]]
                ]
              },
              "properties": {"name": "test"}
            }"#,
        )
        .unwrap();

        let feature = geojson_feature_to_feature(&gf).unwrap();
        // 验证洞被正确解析
        if let Geometry::Polygon(p) = &feature.geometry {
            assert_eq!(p.exterior.len(), 5);
            assert_eq!(p.interiors.len(), 1, "应解析出 1 个洞");
            assert_eq!(p.interiors[0].len(), 5);
        } else {
            panic!("应为 Polygon");
        }

        // 反向
        let gf2 = feature_to_geojson_feature(&feature);
        let json2 = serde_json::to_string(&gf2).unwrap();
        assert!(json2.contains("\"name\":\"test\""), "properties 应保留");
        // 反向后外环+洞都在
        assert!(
            json2.matches("[0.0,0.0]").count() >= 2,
            "外环闭合点应出现至少 2 次"
        );
    }

    #[test]
    fn geojson_roundtrip_multipoint_and_linestring() {
        let gf: geojson::Feature = serde_json::from_str(
            r#"{
              "type": "Feature",
              "geometry": {"type": "MultiPoint", "coordinates": [[1,2],[3,4]]},
              "properties": null
            }"#,
        )
        .unwrap();
        let feature = geojson_feature_to_feature(&gf).unwrap();
        match &feature.geometry {
            Geometry::MultiPoint(pts) => assert_eq!(pts.len(), 2),
            _ => panic!("应为 MultiPoint"),
        }
        let gf2 = feature_to_geojson_feature(&feature);
        let json2 = serde_json::to_string(&gf2).unwrap();
        assert!(json2.contains("\"type\":\"MultiPoint\""));
    }

    #[test]
    fn geojson_geom_collection_rejected() {
        let gf: geojson::Feature = serde_json::from_str(
            r#"{
              "type": "Feature",
              "geometry": {"type": "GeometryCollection", "geometries": []},
              "properties": null
            }"#,
        )
        .unwrap();
        assert!(geojson_feature_to_feature(&gf).is_err());
    }

    #[test]
    fn geojson_roundtrip_multilinestring() {
        // 阶段4 AWMC 明确有 MultiLineString（交接文档警告"不要拍平"），
        // 必须保证双向翻译正确，尤其多条线、每条独立闭合不串。
        let gf: geojson::Feature = serde_json::from_str(
            r#"{
              "type": "Feature",
              "geometry": {
                "type": "MultiLineString",
                "coordinates": [
                  [[0,0],[1,1],[2,2]],
                  [[10,10],[11,11]]
                ]
              },
              "properties": null
            }"#,
        )
        .unwrap();
        let feature = geojson_feature_to_feature(&gf).unwrap();
        match &feature.geometry {
            Geometry::MultiLineString(lines) => {
                assert_eq!(lines.len(), 2, "应有 2 条线");
                assert_eq!(lines[0].len(), 3, "第一条 3 个点");
                assert_eq!(lines[1].len(), 2, "第二条 2 个点");
            }
            _ => panic!("应为 MultiLineString"),
        }
        // 反向：线数和坐标都应保留
        let gf2 = feature_to_geojson_feature(&feature);
        let json2 = serde_json::to_string(&gf2).unwrap();
        assert!(json2.contains("\"type\":\"MultiLineString\""));
        // 两条线没被合并成一个数组（关键：不拍平）
        assert!(
            json2.matches("],[[").count() >= 1,
            "两条线应各自独立成数组"
        );
    }

    #[test]
    fn geojson_roundtrip_multipolygon() {
        // 多个多边形（含带洞），逻辑最复杂；阶段4 疆域 Territory 很可能用 MultiPolygon。
        let gf: geojson::Feature = serde_json::from_str(
            r#"{
              "type": "Feature",
              "geometry": {
                "type": "MultiPolygon",
                "coordinates": [
                  [[[0,0],[0,5],[5,5],[5,0],[0,0]]],
                  [[[10,10],[10,20],[20,20],[20,10],[10,10]],
                   [[12,12],[12,18],[18,18],[18,12],[12,12]]]
                ]
              },
              "properties": null
            }"#,
        )
        .unwrap();
        let feature = geojson_feature_to_feature(&gf).unwrap();
        match &feature.geometry {
            Geometry::MultiPolygon(polys) => {
                assert_eq!(polys.len(), 2, "应有 2 个多边形");
                assert_eq!(polys[0].interiors.len(), 0, "第一个无洞");
                assert_eq!(polys[1].interiors.len(), 1, "第二个有 1 个洞");
                assert_eq!(polys[0].exterior.len(), 5, "外环 5 点");
                assert_eq!(polys[1].interiors[0].len(), 5, "洞 5 点");
            }
            _ => panic!("应为 MultiPolygon"),
        }
        // 反向：多边形数、洞数、坐标全部保留
        let gf2 = feature_to_geojson_feature(&feature);
        let json2 = serde_json::to_string(&gf2).unwrap();
        assert!(json2.contains("\"type\":\"MultiPolygon\""));
        // 含洞的多边形的内环坐标应出现在输出里
        assert!(
            json2.contains("[12.0,12.0]"),
            "洞坐标应保留"
        );
    }

    // ---- §7 日期线探测 ----

    #[test]
    fn date_line_detection() {
        // 正常线（不跨）→ false
        let normal: LineString = vec![[0.0, 0.0], [10.0, 0.0], [20.0, 0.0]];
        assert!(!crosses_date_line(&normal));
        // 跨日期线（170 → -170，差 340 > 180）→ true
        let crossing: LineString = vec![[170.0, 0.0], [-170.0, 0.0]];
        assert!(crosses_date_line(&crossing));
    }

    // ---- TD-2 Feature.id 往返测试 ----

    #[test]
    fn feature_id_roundtrip_with_id() {
        use serde_json::json;

        // 构造一个带顶层 id 的 geojson::Feature
        let gf: geojson::Feature = serde_json::from_str(
            r#"{
              "type": "Feature",
              "id": "f001",
              "geometry": {"type": "Point", "coordinates": [1.0, 2.0]},
              "properties": {"name": "test"}
            }"#,
        )
        .unwrap();

        // 正向翻译：id 应保留
        let feature = geojson_feature_to_feature(&gf).unwrap();
        assert_eq!(feature.id, Some(json!("f001")));

        // 反向翻译：id 应写回
        let gf2 = feature_to_geojson_feature(&feature);
        assert_eq!(gf2.id, Some(GeoJsonId::String("f001".to_string())));
    }

    #[test]
    fn feature_id_roundtrip_without_id() {
        // 构造一个无 id 的 geojson::Feature
        let gf: geojson::Feature = serde_json::from_str(
            r#"{
              "type": "Feature",
              "geometry": {"type": "Point", "coordinates": [1.0, 2.0]},
              "properties": null
            }"#,
        )
        .unwrap();

        // 正向翻译：id 应为 None
        let feature = geojson_feature_to_feature(&gf).unwrap();
        assert_eq!(feature.id, None);

        // 反向翻译：id 应仍为 None
        let gf2 = feature_to_geojson_feature(&feature);
        assert_eq!(gf2.id, None);
    }

    // ---- TD-15 C8: _feature_kind 往返测试 ----

    #[test]
    fn feature_kind_roundtrip_territory() {
        // 构造一个 Territory 的 Feature，存成 GeoJSON 再读回来，kind 不应丢失
        let original = Feature {
            geometry: Geometry::Point([10.0, 20.0]),
            properties: serde_json::json!({"name": "Roman Empire"}),
            kind: FeatureKind::Territory,
            id: None,
        };
        let gf = feature_to_geojson_feature(&original);
        // 验证 _feature_kind 写入了 properties
        let props = gf.properties.as_ref().unwrap();
        assert_eq!(
            props.get("_feature_kind").and_then(|v| v.as_str()),
            Some("Territory"),
            "写入后 properties 应包含 _feature_kind=Territory"
        );

        // 读回来
        let restored = geojson_feature_to_feature(&gf).unwrap();
        assert_eq!(
            restored.kind,
            FeatureKind::Territory,
            "往返后 kind 应仍为 Territory"
        );
    }

    #[test]
    fn feature_kind_roundtrip_normal() {
        // 构造一个 Normal 的 Feature，往返后 kind 仍为 Normal
        let original = Feature {
            geometry: Geometry::Point([10.0, 20.0]),
            properties: serde_json::json!({"name": "Athens"}),
            kind: FeatureKind::Normal,
            id: None,
        };
        let gf = feature_to_geojson_feature(&original);
        let restored = geojson_feature_to_feature(&gf).unwrap();
        assert_eq!(
            restored.kind,
            FeatureKind::Normal,
            "往返后 kind 应仍为 Normal"
        );
    }

    // ---- TD-15 C9: 非标准 properties 包装测试 ----

    #[test]
    fn non_object_properties_not_wrapped() {
        // C9: properties 为数字时，生成的 GeoJSON 的 properties 不应包含 value 键
        // （数字本身被丢弃，只剩后续附加的 _feature_kind）
        let feature = Feature {
            geometry: Geometry::Point([0.0, 0.0]),
            properties: serde_json::json!(42),
            kind: FeatureKind::Normal,
            id: None,
        };
        let gf = feature_to_geojson_feature(&feature);
        let props = gf.properties.as_ref().expect("properties 不应为 None");
        // 不应包含 value 键（旧逻辑会包 {value: 42}）
        assert!(!props.contains_key("value"), "不应包含 value 键，实际: {:?}", props);
        // 原始值 42 不应出现
        assert!(!props.contains_key("42"), "不应包含原始值");
        // _feature_kind 是正常附加的，应该存在
        assert_eq!(
            props.get("_feature_kind").and_then(|v| v.as_str()),
            Some("Normal"),
            "_feature_kind 应正常附加"
        );
    }
}
