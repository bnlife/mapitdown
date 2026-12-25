// 量测命令：薄封装，算法在 geom 模块。

use crate::error::Result;
use crate::geom;

#[tauri::command]
pub fn haversine_distance(a: Vec<f64>, b: Vec<f64>) -> Result<f64> {
    if a.len() != 2 || b.len() != 2 {
        return Err(crate::error::AppError::Invalid("坐标必须是 [lng, lat]".into()));
    }
    Ok(geom::haversine([a[0], a[1]], [b[0], b[1]]))
}

#[tauri::command]
pub fn measure_line(coords: Vec<Vec<f64>>) -> Result<f64> {
    let pts = to_points(coords)?;
    Ok(geom::line_length(&pts))
}

#[tauri::command]
pub fn measure_polygon(coords: Vec<Vec<f64>>) -> Result<f64> {
    let pts = to_points(coords)?;
    geom::polygon_area(&pts)
}

#[tauri::command]
pub fn measure_bbox(bbox: Vec<f64>) -> Result<f64> {
    if bbox.len() != 4 {
        return Err(crate::error::AppError::Invalid("bbox 必须是 4 个元素".into()));
    }
    geom::bbox_area([bbox[0], bbox[1], bbox[2], bbox[3]])
}

#[tauri::command]
pub fn bbox_span(bbox: Vec<f64>) -> Result<Vec<f64>> {
    if bbox.len() != 4 {
        return Err(crate::error::AppError::Invalid("bbox 必须是 4 个元素".into()));
    }
    Ok(geom::span_meters([bbox[0], bbox[1], bbox[2], bbox[3]])?.to_vec())
}

fn to_points(coords: Vec<Vec<f64>>) -> Result<Vec<[f64; 2]>> {
    coords
        .iter()
        .map(|c| {
            if c.len() != 2 {
                Err(crate::error::AppError::Invalid("每个顶点必须是 [lng, lat]".into()))
            } else {
                Ok([c[0], c[1]])
            }
        })
        .collect()
}
