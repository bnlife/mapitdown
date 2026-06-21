// lib.rs — Tauri Builder + 命令注册（阶段2）
// 阶段2新增：mod tile / mod config，get_tile / get_tile_source / set_tile_source 命令
// 缓存和配置统一放在 app_data_dir（Windows: AppData\Roaming\com.mapitdown.app\）

mod config;
pub mod models;
pub mod geom;
pub mod style;
mod tile;
pub mod sources;

use std::path::PathBuf;
use std::sync::Mutex;
use tauri::Manager;
use tauri::State;
use tauri_plugin_log::{Target, TargetKind, RotationStrategy, TimezoneStrategy};
use sources::DataSource;
use sources::user_source::parse_user_geojson;

/// 应用共享状态。
struct AppState {
    cfg: Mutex<config::AppConfig>,
    /// 用户数据目录（config.json / 瓦片缓存 / 标注）。
    data_dir: PathBuf,
    /// Tauri 资源目录（打包后的静态数据源文件）。
    resource_dir: PathBuf,
}

#[tauri::command]
fn greet(name: &str) -> String {
    format!("你好, {}! 这是地图工作台。", name)
}

/// 前端拿瓦片字节。空 Vec = 拿不到。
#[tauri::command]
async fn get_tile(
    z: u32,
    x: u32,
    y: u32,
    state: State<'_, AppState>,
) -> Result<Vec<u8>, String> {
    let (source, data_dir) = {
        let guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
        (guard.tile_source.clone(), state.data_dir.clone())
    };
    let data = tile::fetch_tile(z, x, y, &source, &data_dir).await;
    Ok(data)
}

/// 取当前图源 URL 模板。
#[tauri::command]
fn get_tile_source(state: State<'_, AppState>) -> Result<String, String> {
    let guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
    Ok(guard.tile_source.clone())
}

/// 返回按板块分组的图层清单（硬编码，UI 决策的板块归属和过滤标记）。
#[tauri::command]
fn get_layer_categories() -> serde_json::Value {
    serde_json::json!({
        "ne": [
            {"id":"coastline","label":"海岸线","source":"ne","filtered":false},
            {"id":"lakes","label":"湖泊","source":"ne","filtered":false},
            {"id":"rivers_lake_centerlines","label":"河流中心线","source":"ne","filtered":false},
            {"id":"admin_0_countries","label":"国家","source":"ne","filtered":false},
            {"id":"admin_1_states_provinces","label":"省州","source":"ne","filtered":false},
            {"id":"populated_places","label":"城市","source":"ne","filtered":false},
            {"id":"ports","label":"港口","source":"ne","filtered":false},
            {"id":"urban_areas","label":"现代城区","source":"ne","filtered":false}
        ],
        "world": [
            {"id":"political_background","label":"政治区域","source":"mediterranean","filtered":true},
            {"id":"provinces","label":"行省边界","source":"mediterranean","filtered":true},
            {"id":"roads","label":"道路","source":"mediterranean","filtered":false},
            {"id":"aqueducts","label":"引水渠","source":"mediterranean","filtered":false},
            {"id":"canals","label":"运河","source":"mediterranean","filtered":false},
            {"id":"walls","label":"城墙","source":"mediterranean","filtered":false},
            {"id":"urban_areas","label":"古城城区","source":"mediterranean","filtered":false},
            {"id":"regional_names","label":"区域名标注","source":"mediterranean","filtered":false}
        ],
        "china": [
            {"id":"prefectures","label":"府州","source":"chgis","filtered":true},
            {"id":"counties","label":"县治","source":"chgis","filtered":true},
            {"id":"capitals_all","label":"治所-各级","source":"chgis","filtered":true},
            {"id":"capitals_cnty","label":"治所-县级","source":"chgis","filtered":true},
            {"id":"rivers","label":"河流","source":"chgis","filtered":true}
        ],
        "user": []
    })
}

/// source 名 → cache/sources/ 下的目录名（两者不总一致）。
fn source_to_dir_name(source: &str) -> Result<&str, String> {
    match source {
        "chgis" => Ok("chgis"),
        "mediterranean" => Ok("mediterranean"),
        "ne" => Ok("ne"),
        _ => Err(format!("未知数据源: {}", source)),
    }
}

/// 获取指定图层的 GeoJSON 要素（核心逻辑，接受 resource_dir 路径）。
fn get_layer_features_impl(
    resource_dir: &std::path::Path,
    source: &str,
    category: &str,
    period: Option<i64>,
    bbox: Vec<f64>,
) -> Result<String, String> {
    if bbox.len() != 4 {
        return Err(format!("bbox 必须是 4 个元素 [min_lng, min_lat, max_lng, max_lat]，实际: {} 个", bbox.len()));
    }
    let [min_lng, min_lat, max_lng, max_lat] = [bbox[0], bbox[1], bbox[2], bbox[3]];

    // 校验值的有效性
    if !min_lng.is_finite() || !min_lat.is_finite() || !max_lng.is_finite() || !max_lat.is_finite() {
        return Err("bbox 包含 NaN 或 Infinity 等非有限数值".to_string());
    }
    if min_lat > max_lat {
        return Err(format!("bbox 纬度反序: min_lat({}) > max_lat({})", min_lat, max_lat));
    }
    if min_lat < -90.0 || min_lat > 90.0 || max_lat < -90.0 || max_lat > 90.0 {
        return Err(format!("bbox 纬度超出范围 [-90, 90]: min_lat={}, max_lat={}", min_lat, max_lat));
    }
    if min_lng < -180.0 || min_lng > 180.0 || max_lng < -180.0 || max_lng > 180.0 {
        return Err(format!("bbox 经度超出范围 [-180, 180]: min_lng={}, max_lng={}", min_lng, max_lng));
    }
    // 注意：允许 min_lng > max_lng（跨日界线，如 min_lng=170, max_lng=-170）

    let dir_name = source_to_dir_name(source)?;
    let data_path = resource_dir.join("sources").join(dir_name);
    let bbox = models::Bbox::new(min_lng, min_lat, max_lng, max_lat)?;

    let features: Vec<models::Feature> = match source {
        "chgis" => sources::chgis::ChgisSource::new(&data_path)
            .get_features(category, &bbox, period),
        "mediterranean" => sources::mediterranean::MediterraneanSource::new(&data_path)
            .get_features(category, &bbox, period),
        "ne" => sources::natural_earth::NeSource::new(&data_path)
            .get_features(category, &bbox, period),
        _ => return Err(format!("未知数据源: {}", source)),
    }
    .map_err(|e| {
        log::error!("[lib] get_features 失败: {}", e);
        e
    })?;

    let geojson_features: Vec<geojson::Feature> = features
        .iter()
        .map(geom::feature_to_geojson_feature)
        .collect();

    let fc = geojson::FeatureCollection {
        features: geojson_features,
        bbox: None,
        foreign_members: None,
    };

    serde_json::to_string(&fc).map_err(|e| format!("序列化失败: {}", e))
}

/// 获取指定图层的 GeoJSON 要素。
#[tauri::command]
fn get_layer_features(
    source: String,
    category: String,
    period: Option<i64>,
    bbox: Vec<f64>,
    state: State<'_, AppState>,
) -> Result<String, String> {
    get_layer_features_impl(&state.resource_dir, &source, &category, period, bbox)
}

/// 设置当前图源 URL 模板，并持久化。
#[tauri::command]
fn set_tile_source(url: String, state: State<'_, AppState>) -> Result<(), String> {
    {
        let mut guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
        guard.tile_source = url.clone();
    }
    let data_dir = state.data_dir.clone();
    let cfg_snapshot = {
        let guard = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
        guard.clone()
    };
    config::save(&data_dir, &cfg_snapshot).map_err(|e| format!("保存失败: {}", e))?;
    Ok(())
}

// ============================================================================
// 计算工具命令
// ============================================================================

/// 两点间球面距离（米），Haversine 公式。
/// a/b 格式：[lng, lat]。
#[tauri::command]
fn haversine_distance(a: Vec<f64>, b: Vec<f64>) -> Result<f64, String> {
    if a.len() != 2 {
        return Err(format!("a 必须是 [lng, lat]（2 个元素），实际: {} 个", a.len()));
    }
    if b.len() != 2 {
        return Err(format!("b 必须是 [lng, lat]（2 个元素），实际: {} 个", b.len()));
    }
    Ok(geom::haversine([a[0], a[1]], [b[0], b[1]]))
}

/// 球面多边形面积（平方米）。
/// coords 格式：[[lng, lat], [lng, lat], ...]，至少 3 个点。
#[tauri::command]
fn polygon_area(coords: Vec<Vec<f64>>) -> Result<f64, String> {
    if coords.len() < 3 {
        return Err(format!("多边形至少需要 3 个顶点，实际: {} 个", coords.len()));
    }
    let ring: Vec<models::Coord> = coords
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if c.len() != 2 {
                Err(format!("第 {} 个顶点必须是 [lng, lat]（2 个元素），实际: {} 个", i, c.len()))
            } else {
                Ok([c[0], c[1]])
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(geom::polygon_area_spherical(&ring))
}

/// bbox 球面面积（平方米）。
/// bbox 格式：[min_lng, min_lat, max_lng, max_lat]。
#[tauri::command]
fn bbox_area(bbox: Vec<f64>) -> Result<f64, String> {
    if bbox.len() != 4 {
        return Err(format!("bbox 必须是 4 个元素 [min_lng, min_lat, max_lng, max_lat]，实际: {} 个", bbox.len()));
    }
    let b = models::Bbox::new(bbox[0], bbox[1], bbox[2], bbox[3])?;
    Ok(geom::bbox_area_spherical(&b))
}

// ============================================================================
// 文本标注读写
// ============================================================================

/// 加载标注文件（annotations.geojson），不存在则返回空 FeatureCollection。
#[tauri::command]
fn load_annotations(state: State<'_, AppState>) -> Result<String, String> {
    let path = state.data_dir.join("annotations.geojson");
    match std::fs::read_to_string(&path) {
        Ok(content) => Ok(content),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Ok(r#"{"type":"FeatureCollection","features":[]}"#.to_string())
        }
        Err(e) => Err(format!("读取标注文件失败: {}", e)),
    }
}

/// 保存标注文件（annotations.geojson），覆盖写入。
#[tauri::command]
fn save_annotations(content: String, state: State<'_, AppState>) -> Result<(), String> {
    let path = state.data_dir.join("annotations.geojson");
    std::fs::write(&path, &content)
        .map_err(|e| format!("写入标注文件失败: {}", e))
}

/// 加载用户自选的 GeoJSON 文件图层，返回 FeatureCollection JSON 字符串。
/// 不做 bbox 过滤，全量返回。文件不存在/格式错误/解析失败都返回 Err。
#[tauri::command]
fn load_user_layer(path: String) -> Result<String, String> {
    let features = parse_user_geojson(&path).map_err(|e| {
        log::error!("[lib] load_user_layer 解析失败: {}", e);
        e
    })?;
    let geojson_features: Vec<geojson::Feature> = features
        .iter()
        .map(geom::feature_to_geojson_feature)
        .collect();
    let fc = geojson::FeatureCollection {
        features: geojson_features,
        bbox: None,
        foreign_members: None,
    };
    serde_json::to_string(&fc).map_err(|e| format!("序列化失败: {}", e))
}
// ============================================================================
// 图层样式查询与设置（阶段6）
// ============================================================================

/// 查询指定图层的样式：默认值 + 用户覆盖合并。
#[tauri::command]
fn get_layer_style(
    source: String,
    layer_name: String,
    geometry_type: String,
    state: State<'_, AppState>,
) -> style::LayerStyle {
    let cfg = state.cfg.lock().unwrap();
    let key = style::style_key(&source, &layer_name);
    let default = style::default_style(&source, &layer_name, &geometry_type);
    match cfg.layer_styles.get(&key) {
        Some(override_) => style::merge_style(&default, override_),
        None => default,
    }
}

/// 设置指定图层的样式覆盖，并持久化到 config.json。
#[tauri::command]
fn set_layer_style(
    source: String,
    layer_name: String,
    style: style::LayerStyle,
    state: State<'_, AppState>,
    _app: tauri::AppHandle,
) -> Result<(), String> {
    let mut cfg = state.cfg.lock().map_err(|e| format!("锁失败: {}", e))?;
    let key = style::style_key(&source, &layer_name);
    cfg.layer_styles.insert(key, style);
    let data_dir = state.data_dir.clone();
    config::save(&data_dir, &cfg).map_err(|e| format!("保存配置失败: {}", e))?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .clear_targets()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::Folder {
                        path: PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                            .parent()
                            .unwrap()
                            .join("cache")
                            .join("logs"),
                        file_name: Some("mapitdown".into()),
                    }),
                    Target::new(TargetKind::Webview),
                ])
                .level(if cfg!(debug_assertions) {
                    log::LevelFilter::Debug
                } else {
                    log::LevelFilter::Info
                })
                .level_for("tao", log::LevelFilter::Warn)
                .max_file_size(5 * 1024 * 1024)
                .rotation_strategy(RotationStrategy::KeepSome(7))
                .timezone_strategy(TimezoneStrategy::UseLocal)
                .build(),
        )
        .setup(|app| {
            // 获取 app_data_dir（config / 瓦片缓存 / 标注）
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("无法获取 app_data_dir");
            std::fs::create_dir_all(&data_dir)
                .expect("无法创建 app_data_dir");
            log::debug!("[lib] app_data_dir: {}", data_dir.display());

            // 获取 resource_dir（打包后的静态数据源文件）
            let resource_dir = app
                .path()
                .resource_dir()
                .expect("无法获取 resource_dir");
            log::debug!("[lib] resource_dir: {}", resource_dir.display());

            // 加载配置
            let cfg = config::load_or_init(&data_dir);
            log::debug!("[lib] 当前图源: {}", cfg.tile_source);

            // 存入 managed state
            app.manage(AppState {
                cfg: Mutex::new(cfg),
                data_dir,
                resource_dir,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            greet,
            get_tile,
            get_tile_source,
            set_tile_source,
            get_layer_categories,
            get_layer_features,
            haversine_distance,
            polygon_area,
            bbox_area,
            load_annotations,
            save_annotations,
            load_user_layer,
            get_layer_style,
            set_layer_style
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_layer_categories_structure() {
        let v = get_layer_categories();

        // 四个板块都存在
        assert!(v.get("ne").is_some(), "应有 ne 板块");
        assert!(v.get("world").is_some(), "应有 world 板块");
        assert!(v.get("china").is_some(), "应有 china 板块");
        assert!(v.get("user").is_some(), "应有 user 板块");

        // ne 8 个图层（无过滤）
        let ne = v.get("ne").unwrap().as_array().unwrap();
        assert_eq!(ne.len(), 8, "ne 应有 8 个图层");
        for item in ne {
            assert_eq!(item.get("filtered").unwrap().as_bool().unwrap(), false, "ne 图层 filtered 应全为 false");
        }

        // world 8 个图层（原 AWMC + DARMC，不含 NE）
        let world = v.get("world").unwrap().as_array().unwrap();
        assert_eq!(world.len(), 8, "world 应有 8 个图层");

        // china 5 个图层
        let china = v.get("china").unwrap().as_array().unwrap();
        assert_eq!(china.len(), 5, "china 应有 5 个图层");

        // user 0 个图层
        let user = v.get("user").unwrap().as_array().unwrap();
        assert_eq!(user.len(), 0, "user 应有 0 个图层");

        // 每个条目有 id / label / source / filtered
        let first_china = &china[0];
        assert!(first_china.get("id").is_some(), "条目应有 id");
        assert!(first_china.get("label").is_some(), "条目应有 label");
        assert!(first_china.get("source").is_some(), "条目应有 source");
        assert!(first_china.get("filtered").is_some(), "条目应有 filtered");

        // 验证 china 板块图层 id 列表
        let china_ids: Vec<&str> = china
            .iter()
            .map(|item| item.get("id").unwrap().as_str().unwrap())
            .collect();
        assert_eq!(
            china_ids,
            vec!["prefectures", "counties", "capitals_all", "capitals_cnty", "rivers"]
        );

        // 验证 ne 板块图层 id 列表
        let ne_ids: Vec<&str> = ne
            .iter()
            .map(|item| item.get("id").unwrap().as_str().unwrap())
            .collect();
        assert_eq!(
            ne_ids,
            vec!["coastline", "lakes", "rivers_lake_centerlines", "admin_0_countries",
                 "admin_1_states_provinces", "populated_places", "ports", "urban_areas"]
        );

        // 验证 world 板块最后一个图层是 regional_names（AWMC 区域名标注）
        let last_world = &world[world.len() - 1];
        assert_eq!(last_world.get("id").unwrap().as_str().unwrap(), "regional_names");
        assert_eq!(last_world.get("source").unwrap().as_str().unwrap(), "mediterranean");
    }

    /// 测试用：resource_dir 指向项目根下的 cache/（因为 get_layer_features_impl 会拼 sources/ 子目录）。
    fn test_resource_dir() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("cache")
    }

    #[test]
    fn get_layer_features_ne_coastline() {
        let result = get_layer_features_impl(
            &test_resource_dir(),
            "ne",
            "coastline",
            None,
            vec![-180.0, -90.0, 180.0, 90.0],
        );
        let json = result.expect("ne coastline 应成功返回（数据文件存在，M110回退M50）");
        assert!(json.contains("FeatureCollection"), "返回的字符串应包含 FeatureCollection");
        assert!(!json.is_empty(), "返回不应为空");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("返回的字符串应为合法 JSON");
        let features = parsed.get("features").expect("应有 features 字段").as_array().expect("features 应为数组");
        assert!(!features.is_empty(), "features 应非空（ne coastline 应有要素）");
    }

    #[test]
    fn get_layer_features_unknown_source() {
        let result = get_layer_features_impl(
            &test_resource_dir(),
            "unknown_source",
            "anything",
            None,
            vec![-180.0, -90.0, 180.0, 90.0],
        );
        assert!(result.is_err(), "未知数据源应返回 Err");
        assert!(
            result.unwrap_err().contains("未知数据源"),
            "错误消息应含'未知数据源'"
        );
    }

    #[test]
    fn get_layer_features_mediterranean_roads() {
        let result = get_layer_features_impl(
            &test_resource_dir(),
            "mediterranean",
            "roads",
            None,
            vec![-180.0, -90.0, 180.0, 90.0],
        );
        let json = result.expect("mediterranean roads 应成功返回（数据文件存在）");
        assert!(json.contains("FeatureCollection"), "返回的字符串应包含 FeatureCollection");
        assert!(!json.is_empty(), "返回不应为空");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("返回的字符串应为合法 JSON");
        let features = parsed.get("features").expect("应有 features 字段").as_array().expect("features 应为数组");
        assert!(!features.is_empty(), "mediterranean roads 应有要素");
    }

    // ========== Bug 3: get_layer_features 校验测试 ==========

    #[test]
    fn get_layer_features_nan_bbox_returns_error() {
        let result = get_layer_features_impl(
            &test_resource_dir(),
            "ne",
            "coastline",
            None,
            vec![f64::NAN, -90.0, 180.0, 90.0],
        );
        assert!(result.is_err(), "NaN bbox 应返回 Err");
        assert!(result.unwrap_err().contains("NaN"), "错误消息应含 NaN 相关提示");
    }

    #[test]
    fn get_layer_features_lat_reversed_returns_error() {
        let result = get_layer_features_impl(
            &test_resource_dir(),
            "ne",
            "coastline",
            None,
            vec![-180.0, 90.0, 180.0, -90.0], // min_lat=90 > max_lat=-90
        );
        assert!(result.is_err(), "纬度反序应返回 Err");
        assert!(result.unwrap_err().contains("反序"), "错误消息应含'反序'");
    }

    #[test]
    fn get_layer_features_crosses_date_line_works() {
        // 跨日界线 bbox 应正常工作（min_lng > max_lng 合法）
        let result = get_layer_features_impl(
            &test_resource_dir(),
            "ne",
            "coastline",
            None,
            vec![170.0, -90.0, -170.0, 90.0],
        );
        let json = result.expect("跨日界线 bbox 应正常工作");
        assert!(json.contains("FeatureCollection"), "返回应包含 FeatureCollection");
    }

    #[test]
    fn get_layer_features_lat_out_of_range_returns_error() {
        let result = get_layer_features_impl(
            &test_resource_dir(),
            "ne",
            "coastline",
            None,
            vec![-180.0, -100.0, 180.0, -80.0],
        );
        assert!(result.is_err(), "纬度超范围应返回 Err");
        assert!(result.unwrap_err().contains("超出范围"), "错误消息应含'超出范围'");
    }

    // ========== load_user_layer 测试 ==========

    #[test]
    fn load_user_layer_success() -> Result<(), String> {
        let fixtures_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("fixtures");
        let path = fixtures_dir.join("user_points_sample.geojson");
        let path_str = path.to_str().ok_or_else(|| "测试路径应为合法 UTF-8".to_string())?;
        let json = load_user_layer(path_str.to_string())?;
        assert!(json.contains("FeatureCollection"), "返回应包含 FeatureCollection");
        assert!(!json.is_empty(), "返回不应为空");
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("返回应为合法 JSON");
        let features = parsed.get("features").expect("应有 features 字段").as_array().expect("features 应为数组");
        assert_eq!(features.len(), 154, "user_points_sample 应有 154 个要素");
        Ok(())
    }

    #[test]
    fn load_user_layer_nonexistent_path() {
        let result = load_user_layer("/nonexistent/path/to/file.geojson".to_string());
        assert!(result.is_err(), "不存在的路径应返回 Err");
        let err = result.unwrap_err();
        assert!(
            err.contains("读文件失败") || err.contains("No such file") || err.contains("not found"),
            "错误消息应表明文件读取失败，实际: {}",
            err
        );
    }
}
