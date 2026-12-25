// 球面量测。
// 老项目的设计判断是「不能用平面近似，必须算球面」，这个判断保留；
// 但实现换成球面经度带积分（Chamberlain-Duquette）与球带面积公式，
// 与老项目的 3D 法向量夹角和写法完全不同。

use crate::error::{AppError, Result};

const R: f64 = 6_371_008.8; // 平均地球半径（米）
const D2R: f64 = std::f64::consts::PI / 180.0;

/// 两点球面距离（米），Haversine。
pub fn haversine(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (lng1, lat1) = (a[0] * D2R, a[1] * D2R);
    let (lng2, lat2) = (b[0] * D2R, b[1] * D2R);
    let (dlat, dlng) = (lat2 - lat1, lng2 - lng1);
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlng / 2.0).sin().powi(2);
    2.0 * R * h.sqrt().asin()
}

/// 折线长度（米）。
pub fn line_length(coords: &[[f64; 2]]) -> f64 {
    coords.windows(2).map(|w| haversine(w[0], w[1])).sum()
}

/// 球面多边形面积（平方米），外环坐标 [lng, lat]。
/// 用经度带求和：A = R²/2 · |Σ (λ₂-λ₁)(2 + sinφ₁ + sinφ₂)| / 2 的等价形式，
/// 经度差归一化到 [-π, π] 以正确处理跨日界线。
pub fn polygon_area(ring: &[[f64; 2]]) -> Result<f64> {
    if ring.len() < 3 {
        return Err(AppError::Invalid("多边形至少需要 3 个顶点".into()));
    }
    let mut sum = 0.0f64;
    let n = ring.len();
    for i in 0..n {
        let p = ring[i];
        let q = ring[(i + 1) % n];
        let d_lng = normalize_lng_delta(q[0] - p[0]) * D2R;
        sum += d_lng * (2.0 + (p[1] * D2R).sin() + (q[1] * D2R).sin());
    }
    Ok((R * R * sum / 2.0).abs())
}

/// 球带面积：bbox = [min_lng, min_lat, max_lng, max_lat]。
pub fn bbox_area(bbox: [f64; 4]) -> Result<f64> {
    let [min_lng, min_lat, max_lng, max_lat] = bbox;
    if min_lat > max_lat {
        return Err(AppError::Invalid("纬度反序".into()));
    }
    if !(-90.0..=90.0).contains(&min_lat) || !(-90.0..=90.0).contains(&max_lat) {
        return Err(AppError::Invalid("纬度超出 [-90, 90]".into()));
    }
    let d_lng = normalize_lng_delta(max_lng - min_lng) * D2R;
    let d_sin_lat = (max_lat * D2R).sin() - (min_lat * D2R).sin();
    Ok((R * R * d_lng * d_sin_lat).abs())
}

/// 把经度差归一化到 [-180, 180]，处理跨日界线。
fn normalize_lng_delta(d: f64) -> f64 {
    let mut v = d % 360.0;
    if v > 180.0 {
        v -= 360.0;
    } else if v < -180.0 {
        v += 360.0;
    }
    v
}

/// 视口中心到边界的近似跨度（米），用于比例尺/精度提示。
pub fn span_meters(bbox: [f64; 4]) -> Result<[f64; 2]> {
    let [min_lng, min_lat, max_lng, max_lat] = bbox;
    let mid_lat = (min_lat + max_lat) / 2.0;
    let width = haversine([min_lng, mid_lat], [max_lng, mid_lat]);
    let height = haversine([min_lng, min_lat], [min_lng, max_lat]);
    Ok([width, height])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn haversine_known_distance() {
        // 赤道上一度约 111.2 km
        let d = haversine([0.0, 0.0], [1.0, 0.0]);
        assert!((d - 111_195.0).abs() < 100.0, "got {}", d);
    }

    #[test]
    fn polygon_area_quarter_sphere() {
        // 赤道 0~90E、0~90N 的四分之一球面 ≈ πR²/2
        let ring = vec![[0.0, 0.0], [90.0, 0.0], [90.0, 90.0], [0.0, 90.0], [0.0, 0.0]];
        let a = polygon_area(&ring).unwrap();
        let expected = std::f64::consts::PI * R * R / 2.0;
        assert!((a - expected).abs() / expected < 0.02, "got {} expected {}", a, expected);
    }

    #[test]
    fn polygon_needs_three_points() {
        assert!(polygon_area(&[[0.0, 0.0], [1.0, 1.0]]).is_err());
    }

    #[test]
    fn bbox_area_matches_polygon() {
        let bbox = [0.0, 0.0, 90.0, 90.0];
        let a = bbox_area(bbox).unwrap();
        let expected = std::f64::consts::PI * R * R / 2.0;
        assert!((a - expected).abs() / expected < 0.001);
    }

    #[test]
    fn crosses_date_line() {
        // 170E → 170W 应视为 20 度而非 340 度
        assert!((normalize_lng_delta(-170.0 - 170.0) - 20.0).abs() < 1e-9);
    }
}
