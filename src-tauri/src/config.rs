// 配置仓库：图源目录（底图 + 叠加层）、当前底图、视口。
// v2 起区分「底图（唯一、互斥、不透明）」与「叠加层（可多个、透明、可排序）」。
// 老配置通过 schema_version 迁移：按 id 补齐内置预设，不覆盖用户自定义项。

use crate::error::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const CONFIG_SCHEMA_VERSION: u32 = 12;

/// 中文地名标注层（lyrs=h）在 v11 前的模板：整张瓦片里同时烤进了道路线段、POI 图标和地名。
pub const GOOGLE_LABEL_TEMPLATE_V10: &str = "https://grc.io0.co/maps/vt?lyrs=h&x={x}&y={y}&z={z}";

/// v11 起的模板：追加 apistyle 关闭道路几何（s.t:3）与 POI（s.t:2），只留中文地名 / 路名文字 / 水系名。
/// 路名文字和地名同属标签组（s.t:1），apistyle 只能把线条与 POI 图标去掉，无法只删路名。
pub const GOOGLE_LABEL_TEMPLATE: &str = "https://grc.io0.co/maps/vt?lyrs=h&x={x}&y={y}&z={z}&apistyle=s.t%3A3%7Cp.v%3Aoff%2Cs.t%3A2%7Cp.v%3Aoff";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    #[default]
    Basemap,
    Overlay,
}

fn default_tile_size() -> u32 {
    256
}
fn default_max_zoom() -> u32 {
    19
}
fn default_opacity() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileSource {
    pub id: String,
    pub name: String,
    /// 顶栏快捷开关用的短名（如「铁路」「水系」）；自定义源可为空，前端回退到 name。
    #[serde(default)]
    pub short_name: String,
    pub template: String,
    #[serde(default)]
    pub attribution: String,
    #[serde(default = "default_tile_size")]
    pub tile_size: u32,
    #[serde(default)]
    pub min_zoom: u32,
    #[serde(default = "default_max_zoom")]
    pub max_zoom: u32,
    /// 底图或叠加层。老配置缺省为底图。
    #[serde(default)]
    pub kind: SourceKind,
    /// UI 分组名：地形 / 影像 / 街道 / 专题 / 参考 / 其他。
    #[serde(default)]
    pub category: String,
    /// 叠加层默认不透明度，底图恒为 1.0。
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    /// 内置预设不可删除；用户自定义可删除。
    #[serde(default)]
    pub builtin: bool,
}

struct Preset {
    id: &'static str,
    name: &'static str,
    short_name: &'static str,
    template: &'static str,
    attribution: &'static str,
    category: &'static str,
    kind: SourceKind,
    max_zoom: u32,
    /// 叠加层默认不透明度（底图恒为 1.0）。
    opacity: f32,
}

/// 内置预设表。只收录本机实测可达的源；不透明者归底图，PNG 带 alpha 者归叠加层。
/// ArcGIS REST 瓦片是 {z}/{y}/{x} 顺序，标准 XYZ 是 {z}/{x}/{y}，模板自身表达顺序。
const PRESETS: &[Preset] = &[
    Preset {
        id: "default",
        name: "ArcGIS 地形阴影",
        short_name: "",
        template: "https://server.arcgisonline.com/ArcGIS/rest/services/World_Shaded_Relief/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, World Shaded Relief",
        category: "地形",
        kind: SourceKind::Basemap,
        max_zoom: 13,
        opacity: 1.0,
    },
    Preset {
        id: "esri-terrain-base",
        name: "Esri 地形基底",
        short_name: "",
        template: "https://server.arcgisonline.com/ArcGIS/rest/services/World_Terrain_Base/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, World Terrain Base",
        category: "地形",
        kind: SourceKind::Basemap,
        max_zoom: 13,
        opacity: 1.0,
    },
    // 「寰宇世界」站点里的「全球地形」(Topography.Satellite.TopographyGlobal)。
    // 路径格式特殊：{z} 与 {y} 各出现两次，靠模板自身的占位符表达，无需额外规则。
    Preset {
        id: "maps-for-free-relief",
        name: "全球地形",
        short_name: "",
        template: "https://maps-for-free.com/layer/relief/z{z}/row{y}/{z}_{x}-{y}.jpg",
        attribution: "maps-for-free.com, Global Relief",
        category: "地形",
        kind: SourceKind::Basemap,
        max_zoom: 11,
        opacity: 1.0,
    },
    Preset {
        id: "esri-imagery",
        name: "Esri 卫星影像",
        short_name: "",
        template: "https://server.arcgisonline.com/ArcGIS/rest/services/World_Imagery/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, Maxar, Earthstar Geographics",
        category: "影像",
        kind: SourceKind::Basemap,
        max_zoom: 19,
        opacity: 1.0,
    },
    Preset {
        id: "google-sat",
        name: "谷歌卫星影像",
        short_name: "",
        template: "https://grc.io0.co/maps/vt?lyrs=s&x={x}&y={y}&z={z}",
        attribution: "Google",
        category: "影像",
        kind: SourceKind::Basemap,
        max_zoom: 20,
        opacity: 1.0,
    },
    Preset {
        id: "google-sat-label",
        name: "谷歌影像+标注",
        short_name: "",
        template: "https://grc.io0.co/maps/vt?lyrs=y&x={x}&y={y}&z={z}",
        attribution: "Google",
        category: "影像",
        kind: SourceKind::Basemap,
        max_zoom: 20,
        opacity: 1.0,
    },
    Preset {
        id: "yandex-sat",
        name: "Yandex 卫星",
        short_name: "",
        template: "https://core-sat.maps.yandex.net/tiles?l=sat&x={x}&y={y}&z={z}",
        attribution: "Yandex",
        category: "影像",
        kind: SourceKind::Basemap,
        max_zoom: 20,
        opacity: 1.0,
    },
    Preset {
        id: "eox-sentinel2",
        name: "Sentinel-2 无云",
        short_name: "",
        template: "https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/{z}/{y}/{x}.jpg",
        attribution: "EOX, Sentinel-2 cloudless",
        category: "影像",
        kind: SourceKind::Basemap,
        max_zoom: 14,
        opacity: 1.0,
    },
    Preset {
        id: "esri-street",
        name: "Esri 世界街道",
        short_name: "",
        template: "https://server.arcgisonline.com/ArcGIS/rest/services/World_Street_Map/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, World Street Map",
        category: "街道",
        kind: SourceKind::Basemap,
        max_zoom: 19,
        opacity: 1.0,
    },
    Preset {
        id: "google-street",
        name: "谷歌街道",
        short_name: "",
        template: "https://grc.io0.co/maps/vt?lyrs=m&x={x}&y={y}&z={z}",
        attribution: "Google",
        category: "街道",
        kind: SourceKind::Basemap,
        max_zoom: 20,
        opacity: 1.0,
    },
    Preset {
        id: "geoq-hydro",
        name: "GEOQ 水系专题",
        short_name: "",
        template: "https://thematic.geoq.cn/arcgis/rest/services/ThematicMaps/WorldHydroMap/MapServer/tile/{z}/{y}/{x}",
        attribution: "GEOQ",
        category: "专题",
        kind: SourceKind::Basemap,
        max_zoom: 16,
        opacity: 1.0,
    },
    Preset {
        id: "esri-boundaries",
        name: "地名与边界",
        short_name: "边界",
        template: "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Boundaries_and_Places/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, World Boundaries and Places",
        category: "参考",
        kind: SourceKind::Overlay,
        max_zoom: 19,
        opacity: 1.0,
    },
    // Google 标注层（lyrs=h）：调色板 PNG 带 tRNS，透明底、默认中文地名，字号明显大于 Esri 的英文注记。
    // 原始 h 瓦片同时画了道路线段 + POI 图标 + 地名；v11 起用 apistyle 关掉道路几何与 POI，只留中文地名文字，
    // 避免和独立「道路网」叠加层重复；apistyle 是 Google 内部参数，实测 grc.io0.co 镜像 z8–z19 生效。
    Preset {
        id: "google-label-zh",
        name: "中文地名标注",
        short_name: "中文标注",
        template: GOOGLE_LABEL_TEMPLATE,
        attribution: "Google",
        category: "参考",
        kind: SourceKind::Overlay,
        max_zoom: 19,
        opacity: 1.0,
    },
    Preset {
        id: "esri-transportation",
        name: "道路网",
        short_name: "道路",
        template: "https://server.arcgisonline.com/ArcGIS/rest/services/Reference/World_Transportation/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, World Transportation",
        category: "参考",
        kind: SourceKind::Overlay,
        max_zoom: 19,
        opacity: 1.0,
    },
    Preset {
        id: "esri-ocean-ref",
        name: "海洋注记",
        short_name: "海洋",
        template: "https://server.arcgisonline.com/ArcGIS/rest/services/Ocean/World_Ocean_Reference/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, World Ocean Reference",
        category: "参考",
        kind: SourceKind::Overlay,
        max_zoom: 16,
        opacity: 1.0,
    },
    // 官方 Living Atlas 透明水系叠加层：PNG32 带 alpha，实测只有河流线、湖泊面与河流名注记，
    // 无海洋填充，正好叠在已含海洋的地形底图上。全球尺度内容到 1:2,300,000，故 max_zoom 取 13。
    Preset {
        id: "esri-hydro-ref",
        name: "水系参考（河流/湖泊）",
        short_name: "水系",
        template: "https://tiles.arcgis.com/tiles/P3ePLMYs2RVChkJx/arcgis/rest/services/Esri_Hydro_Reference_Overlay/MapServer/tile/{z}/{y}/{x}",
        attribution: "Esri, Hydro Reference Overlay",
        category: "参考",
        kind: SourceKind::Overlay,
        max_zoom: 13,
        opacity: 1.0,
    },
    // 「寰宇世界」(street.huawei.com.tw) 站点的「全球-铁路网」：OSM.Normal.globalrail，
    // 即 OpenRailwayMap 标准层。透明调色板 PNG，按 512 高清瓦片绘制、tileSize 256 渲染；
    // 实测透明、z0–z19 可达（高缩放有无内容取决于 OSM 数据覆盖），与站点 maxZoom 19 一致。
    Preset {
        id: "openrailway-global",
        name: "全球铁路网",
        short_name: "铁路",
        template: "https://a.tiles.openrailwaymap.org/standard/{z}/{x}/{y}.png",
        attribution: "OpenStreetMap contributors, OpenRailwayMap",
        category: "参考",
        kind: SourceKind::Overlay,
        max_zoom: 19,
        opacity: 1.0,
    },
];

/// v6 起淘汰的内置预设 id。迁移时只移除 builtin 项，用户自定义项一律保留。
const RETIRED_PRESETS: &[&str] = &[
    "esri-hillshade",
    "esri-topo",
    "google-terrain",
    "esri-light-gray",
    "esri-dark-gray",
    "esri-natgeo",
    "esri-physical",
    "esri-ocean-base",
    "osmfr",
    "osm-hot",
];

/// v10 淘汰的内置预设 id：三条 NASA GIBS 气象叠加层（向日葵-9 红外 / VIIRS 真彩 / IMERG 降水）。
/// 实机叠加到底图后画质与观感不佳，用户要求整体回滚；迁移时只删 builtin 项，自定义项保留。
const RETIRED_PRESETS_V10: &[&str] = &[
    "gibs-himawari-ir",
    "gibs-viirs-truecolor",
    "gibs-imerg-precip",
];

pub fn builtin_sources() -> Vec<TileSource> {
    PRESETS
        .iter()
        .map(|p| TileSource {
            id: p.id.into(),
            name: p.name.into(),
            short_name: p.short_name.into(),
            template: p.template.into(),
            attribution: p.attribution.into(),
            tile_size: 256,
            min_zoom: 0,
            max_zoom: p.max_zoom,
            kind: p.kind,
            category: p.category.into(),
            opacity: p.opacity,
            builtin: true,
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Viewport {
    #[serde(default = "default_center")]
    pub center: [f64; 2],
    #[serde(default = "default_zoom")]
    pub zoom: f64,
}

fn default_center() -> [f64; 2] {
    [105.0, 35.0]
}
fn default_zoom() -> f64 {
    3.0
}

impl Default for Viewport {
    fn default() -> Self {
        Viewport {
            center: default_center(),
            zoom: default_zoom(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default = "default_sources")]
    pub sources: Vec<TileSource>,
    /// 当前底图 id（沿用老字段名，语义收窄为「唯一的底图」）。
    #[serde(default = "default_active")]
    pub active_source_id: String,
    #[serde(default)]
    pub viewport: Viewport,
}

fn default_sources() -> Vec<TileSource> {
    builtin_sources()
}
fn default_active() -> String {
    "default".into()
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            schema_version: CONFIG_SCHEMA_VERSION,
            sources: default_sources(),
            active_source_id: default_active(),
            viewport: Viewport::default(),
        }
    }
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("config.json")
}

/// 所有瓦片缓存的根目录（按图源 id 分目录，天然支持多源并存）。
pub fn cache_root(data_dir: &Path) -> PathBuf {
    data_dir.join("cache").join("tiles")
}

/// 瓦片缓存目录：按图源 id 分目录，避免不同图源共用同一路径。
pub fn tile_cache_path(data_dir: &Path, source_id: &str, z: u32, x: u32, y: u32) -> PathBuf {
    cache_root(data_dir)
        .join(sanitize_id(source_id))
        .join(z.to_string())
        .join(x.to_string())
        .join(format!("{}.tile", y))
}

pub fn sanitize_id(source_id: &str) -> String {
    source_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// 读取配置：文件缺失或内容损坏时回退到默认并落盘一份，保证后续行为稳定。
pub fn load_or_init(data_dir: &Path) -> Result<AppConfig> {
    let path = config_path(data_dir);
    let mut cfg = match std::fs::read_to_string(&path) {
        Ok(text) => match serde_json::from_str::<AppConfig>(&text) {
            Ok(c) => c,
            Err(e) => {
                log::warn!("[config] 配置解析失败，回退默认并重建: {}", e);
                let def = AppConfig::default();
                save(data_dir, &def)?;
                def
            }
        },
        Err(e) => {
            log::info!("[config] 配置不可用({})，初始化默认配置", e);
            let def = AppConfig::default();
            save(data_dir, &def)?;
            def
        }
    };
    let version_before = cfg.schema_version;
    let active_before = cfg.active_source_id.clone();
    let count_before = cfg.sources.len();
    let migrated = migrate(&mut cfg);
    if version_before < 11 {
        // v11 中文地名标注层模板加了 apistyle，旧缓存瓦片里烤着道路线段，直接清掉该源缓存目录让它重下。
        let stale = cache_root(data_dir).join(sanitize_id("google-label-zh"));
        if stale.exists() {
            let _ = std::fs::remove_dir_all(&stale);
        }
    }
    if version_before < 12 {
        // v12 水系参考瓦片下载后去掉行政边界与国名，旧缓存是带边界/国名的原图，清掉让它重下。
        let stale = cache_root(data_dir).join(sanitize_id(crate::hydro::HYDRO_REF_SOURCE_ID));
        if stale.exists() {
            let _ = std::fs::remove_dir_all(&stale);
        }
    }
    // normalize 会把失效的底图引用（例如指向已淘汰预设）回退到可用底图，
    // 连同迁移结果一起落盘，避免 config.json 长期留着无效 id。
    let cfg = normalize(cfg);
    if migrated
        || cfg.schema_version != version_before
        || cfg.active_source_id != active_before
        || cfg.sources.len() != count_before
    {
        save(data_dir, &cfg)?;
        log::info!(
            "[config] 已整理到 schema v{}，共 {} 个图源，底图 {}",
            cfg.schema_version,
            cfg.sources.len(),
            cfg.active_source_id
        );
    }
    Ok(cfg)
}

/// 老配置迁移：按 id 补齐内置预设，不覆盖用户自定义项。
/// v6 起额外清除已淘汰的内置预设——它们已经写进了老安装落盘的 config.json，
/// 光改预设表不会让界面变干净，必须靠 schema 迁移删掉。
/// 返回是否发生了迁移（需要落盘）。
fn migrate(cfg: &mut AppConfig) -> bool {
    if cfg.schema_version >= CONFIG_SCHEMA_VERSION {
        return false;
    }
    if cfg.schema_version < 6 {
        cfg.sources
            .retain(|s| !(s.builtin && RETIRED_PRESETS.contains(&s.id.as_str())));
    }
    // v10：砍掉三条 GIBS 气象叠加层（只删内置项）
    if cfg.schema_version < 10 {
        cfg.sources
            .retain(|s| !(s.builtin && RETIRED_PRESETS_V10.contains(&s.id.as_str())));
    }
    // v11：内置中文地名标注层从「带道路+POI」的原始 h 模板升级为 apistyle 纯地名模板
    //（仅当仍是旧内置模板时才改，用户手动改过模板的不动）。
    if cfg.schema_version < 11 {
        for s in cfg.sources.iter_mut() {
            if s.builtin && s.id == "google-label-zh" && s.template == GOOGLE_LABEL_TEMPLATE_V10 {
                s.template = GOOGLE_LABEL_TEMPLATE.into();
            }
        }
    }
    for preset in builtin_sources() {
        if let Some(existing) = cfg.sources.iter_mut().find(|s| s.id == preset.id) {
            // 只补展示性元数据，保留用户可能改过的 template / name / kind。
            existing.builtin = true;
            if existing.category.is_empty() {
                existing.category = preset.category;
            }
            if existing.short_name.is_empty() {
                existing.short_name = preset.short_name;
            }
        } else {
            cfg.sources.push(preset);
        }
    }
    cfg.schema_version = CONFIG_SCHEMA_VERSION;
    true
}

fn normalize(mut cfg: AppConfig) -> AppConfig {
    if cfg.sources.is_empty() {
        cfg.sources = builtin_sources();
    }
    let valid_basemap = |id: &str| {
        cfg.sources
            .iter()
            .any(|s| s.id == id && s.kind == SourceKind::Basemap)
    };
    if !valid_basemap(&cfg.active_source_id) {
        cfg.active_source_id = cfg
            .sources
            .iter()
            .find(|s| s.kind == SourceKind::Basemap)
            .map(|s| s.id.clone())
            .unwrap_or_else(|| cfg.sources[0].id.clone());
    }
    cfg
}

pub fn save(data_dir: &Path, cfg: &AppConfig) -> Result<()> {
    let path = config_path(data_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| AppError::Config(e.to_string()))?;
    std::fs::write(&path, text)?;
    log::info!("[config] 已保存 {}", path.display());
    Ok(())
}

/// 当前底图。绝不返回叠加层。
pub fn active_source(cfg: &AppConfig) -> Result<TileSource> {
    cfg.sources
        .iter()
        .find(|s| s.id == cfg.active_source_id && s.kind == SourceKind::Basemap)
        .or_else(|| cfg.sources.iter().find(|s| s.kind == SourceKind::Basemap))
        .cloned()
        .ok_or_else(|| AppError::Config("没有可用的底图".into()))
}

/// 按 id 取任意图源（底图或叠加层），供瓦片管线使用。
pub fn source_by_id(cfg: &AppConfig, id: &str) -> Result<TileSource> {
    cfg.sources
        .iter()
        .find(|s| s.id == id)
        .cloned()
        .ok_or_else(|| AppError::Config(format!("图源不存在: {id}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_unique_ids() {
        let all = builtin_sources();
        let mut ids: Vec<&str> = all.iter().map(|s| s.id.as_str()).collect();
        ids.sort_unstable();
        let before = ids.len();
        ids.dedup();
        assert_eq!(before, ids.len());
    }

    #[test]
    fn presets_split_into_basemap_and_overlay() {
        let all = builtin_sources();
        let overlays: Vec<&str> = all
            .iter()
            .filter(|s| s.kind == SourceKind::Overlay)
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(
            overlays,
            vec![
                "esri-boundaries",
                "google-label-zh",
                "esri-transportation",
                "esri-ocean-ref",
                "esri-hydro-ref",
                "openrailway-global"
            ]
        );
        assert!(all
            .iter()
            .filter(|s| s.kind == SourceKind::Overlay)
            .all(|s| !s.short_name.is_empty()));
        assert!(all.iter().all(|s| s.kind == SourceKind::Basemap || !s.category.is_empty()));
        assert!(all.iter().all(|s| s.builtin));
    }

    #[test]
    fn presets_templates_carry_placeholders() {
        for s in builtin_sources() {
            assert!(s.template.contains("{z}"), "{} 缺 {{z}}", s.id);
            assert!(s.template.contains("{x}") && s.template.contains("{y}"));
        }
    }

    #[test]
    fn chinese_label_preset_is_styled_without_roads_or_poi() {
        let s = builtin_sources()
            .into_iter()
            .find(|s| s.id == "google-label-zh")
            .unwrap();
        assert_eq!(s.template, GOOGLE_LABEL_TEMPLATE);
        assert!(s.template.contains("lyrs=h"));
        assert!(s.template.contains("apistyle=s.t%3A3%7Cp.v%3Aoff%2Cs.t%3A2%7Cp.v%3Aoff"));
        let url = crate::tile::render_template(&s.template, 13, 6833, 3338).unwrap();
        assert!(url.contains("&x=6833&y=3338&z=13"));
        assert!(url.ends_with("&apistyle=s.t%3A3%7Cp.v%3Aoff%2Cs.t%3A2%7Cp.v%3Aoff"));
    }

    #[test]
    fn migrate_v11_upgrades_builtin_chinese_label_template_only() {
        // v10 配置：内置中文标注层还是旧的带道路模板 → 升 v11 换成 apistyle 模板
        let mut cfg = AppConfig {
            schema_version: 10,
            ..AppConfig::default()
        };
        cfg.sources
            .iter_mut()
            .find(|s| s.id == "google-label-zh")
            .unwrap()
            .template = GOOGLE_LABEL_TEMPLATE_V10.into();
        cfg.sources.push(TileSource {
            id: "my-label".into(),
            name: "我的标注".into(),
            short_name: "自定".into(),
            template: GOOGLE_LABEL_TEMPLATE_V10.into(),
            attribution: "".into(),
            tile_size: 256,
            min_zoom: 0,
            max_zoom: 19,
            kind: SourceKind::Overlay,
            category: "参考".into(),
            opacity: 1.0,
            builtin: false,
        });
        assert!(migrate(&mut cfg));
        assert_eq!(cfg.schema_version, CONFIG_SCHEMA_VERSION);
        let label = cfg
            .sources
            .iter()
            .find(|s| s.id == "google-label-zh")
            .unwrap();
        assert_eq!(label.template, GOOGLE_LABEL_TEMPLATE);
        let custom = cfg.sources.iter().find(|s| s.id == "my-label").unwrap();
        assert_eq!(custom.template, GOOGLE_LABEL_TEMPLATE_V10);

        // 内置项但模板被用户改过：迁移不覆盖
        let mut cfg2 = AppConfig {
            schema_version: 10,
            ..AppConfig::default()
        };
        cfg2.sources
            .iter_mut()
            .find(|s| s.id == "google-label-zh")
            .unwrap()
            .template = "https://example.com/{z}/{x}/{y}.png".into();
        assert!(migrate(&mut cfg2));
        assert_eq!(
            cfg2.sources
                .iter()
                .find(|s| s.id == "google-label-zh")
                .unwrap()
                .template,
            "https://example.com/{z}/{x}/{y}.png"
        );
    }

    #[test]
    fn migrate_keeps_custom_and_adds_presets() {
        let mut cfg = AppConfig {
            schema_version: 0,
            sources: vec![TileSource {
                id: "default".into(),
                name: "我改过的地形阴影".into(),
                short_name: "".into(),
                template: "https://example.com/{z}/{x}/{y}.png".into(),
                attribution: "".into(),
                tile_size: 256,
                min_zoom: 0,
                max_zoom: 19,
                kind: SourceKind::Basemap,
                category: "".into(),
                opacity: 1.0,
                builtin: false,
            }],
            active_source_id: "default".into(),
            viewport: Viewport::default(),
        };
        assert!(migrate(&mut cfg));
        assert_eq!(cfg.schema_version, CONFIG_SCHEMA_VERSION);
        assert_eq!(cfg.sources.len(), builtin_sources().len());
        let d = cfg.sources.iter().find(|s| s.id == "default").unwrap();
        assert_eq!(d.name, "我改过的地形阴影");
        assert!(d.builtin);
        assert_eq!(d.category, "地形");
        assert_eq!(d.template, "https://example.com/{z}/{x}/{y}.png");
    }

    fn old_preset(id: &str) -> TileSource {
        TileSource {
            id: id.into(),
            name: format!("旧 {id}"),
            short_name: "".into(),
            template: "https://example.com/{z}/{x}/{y}.png".into(),
            attribution: "".into(),
            tile_size: 256,
            min_zoom: 0,
            max_zoom: 19,
            kind: SourceKind::Basemap,
            category: "素底".into(),
            opacity: 1.0,
            builtin: true,
        }
    }

    #[test]
    fn migrate_v5_retires_builtin_presets_and_keeps_custom() {
        // 模拟 v5 落盘配置：带着已淘汰的内置预设 + 自定义图源 + 缺最新叠加层。
        let mut cfg = AppConfig {
            schema_version: 5,
            ..AppConfig::default()
        };
        for id in RETIRED_PRESETS {
            cfg.sources.push(old_preset(id));
        }
        cfg.sources.retain(|s| s.id != "esri-hydro-ref");
        cfg.sources.push(TileSource {
            id: "my-layer".into(),
            name: "我的图源".into(),
            short_name: "".into(),
            template: "https://example.com/{z}/{x}/{y}.png".into(),
            attribution: "".into(),
            tile_size: 256,
            min_zoom: 0,
            max_zoom: 19,
            kind: SourceKind::Basemap,
            category: "".into(),
            opacity: 1.0,
            builtin: false,
        });
        cfg.active_source_id = "esri-light-gray".into();
        assert!(migrate(&mut cfg));
        assert_eq!(cfg.schema_version, CONFIG_SCHEMA_VERSION);
        assert_eq!(cfg.sources.len(), builtin_sources().len() + 1);
        assert!(RETIRED_PRESETS
            .iter()
            .all(|id| !cfg.sources.iter().any(|s| s.id == *id)));
        assert!(cfg.sources.iter().any(|s| s.id == "esri-hydro-ref"));
        let custom = cfg.sources.iter().find(|s| s.id == "my-layer").unwrap();
        assert!(!custom.builtin);
        assert_eq!(custom.template, "https://example.com/{z}/{x}/{y}.png");
        // 失效的底图引用由 normalize 兜底回退到可用底图。
        assert_eq!(normalize(cfg).active_source_id, "default");
    }

    #[test]
    fn migrate_v6_adds_chinese_label_overlay_only() {
        // v6 已经是干净配置，升到 v7 只应补齐新叠加层，不重跑淘汰、不动已有项。
        let mut cfg = AppConfig {
            schema_version: 6,
            ..AppConfig::default()
        };
        cfg.sources.retain(|s| s.id != "google-label-zh");
        let n = cfg.sources.len();
        cfg.sources.push(TileSource {
            id: "my-label".into(),
            name: "我的标注".into(),
            short_name: "".into(),
            template: "https://example.com/{z}/{x}/{y}.png".into(),
            attribution: "".into(),
            tile_size: 256,
            min_zoom: 0,
            max_zoom: 19,
            kind: SourceKind::Overlay,
            category: "".into(),
            opacity: 1.0,
            builtin: false,
        });
        assert!(migrate(&mut cfg));
        assert_eq!(cfg.schema_version, CONFIG_SCHEMA_VERSION);
        assert_eq!(cfg.sources.len(), n + 2);
        let added = cfg.sources.iter().find(|s| s.id == "google-label-zh").unwrap();
        assert_eq!(added.kind, SourceKind::Overlay);
        assert_eq!(added.max_zoom, 19);
        assert_eq!(added.category, "参考");
        assert!(added.builtin);
        let custom = cfg.sources.iter().find(|s| s.id == "my-label").unwrap();
        assert!(!custom.builtin);
        assert_eq!(custom.template, "https://example.com/{z}/{x}/{y}.png");
    }

    #[test]
    fn migrate_v7_adds_railway_overlay_only() {
        // v7 配置升到 v8：只补「全球铁路网」，旧项与自定义项保持不动。
        let mut cfg = AppConfig {
            schema_version: 7,
            ..AppConfig::default()
        };
        cfg.sources.retain(|s| s.id != "openrailway-global");
        cfg.sources.push(TileSource {
            id: "my-rail".into(),
            name: "我的铁路".into(),
            short_name: "自定".into(),
            template: "https://example.com/{z}/{x}/{y}.png".into(),
            attribution: "".into(),
            tile_size: 256,
            min_zoom: 0,
            max_zoom: 19,
            kind: SourceKind::Overlay,
            category: "".into(),
            opacity: 1.0,
            builtin: false,
        });
        let n = cfg.sources.len();
        assert!(migrate(&mut cfg));
        assert_eq!(cfg.schema_version, CONFIG_SCHEMA_VERSION);
        assert_eq!(cfg.sources.len(), n + 1);
        let rail = cfg.sources.iter().find(|s| s.id == "openrailway-global").unwrap();
        assert_eq!(rail.name, "全球铁路网");
        assert_eq!(rail.short_name, "铁路");
        assert_eq!(rail.kind, SourceKind::Overlay);
        assert_eq!(rail.category, "参考");
        assert_eq!(rail.max_zoom, 19);
        assert!(rail.builtin);
        assert_eq!(
            rail.template,
            "https://a.tiles.openrailwaymap.org/standard/{z}/{x}/{y}.png"
        );
        // 国内铁路（tile.renchang.me）按用户要求不纳入。
        assert!(cfg.sources.iter().all(|s| !s.template.contains("renchang")));
        // 自定义项原样保留
        let custom = cfg.sources.iter().find(|s| s.id == "my-rail").unwrap();
        assert!(!custom.builtin);
        assert_eq!(custom.short_name, "自定");
    }

    #[test]
    fn migrate_v9_retires_weather_overlays_and_keeps_custom() {
        // v9 配置升到 v10：删掉三条 GIBS 气象叠加层（只删内置项），自定义项与其它叠加层保持不动。
        let mut cfg = AppConfig {
            schema_version: 9,
            ..AppConfig::default()
        };
        for id in RETIRED_PRESETS_V10 {
            let mut s = old_preset(id);
            s.kind = SourceKind::Overlay;
            s.name = format!("旧气象 {id}");
            cfg.sources.push(s);
        }
        // 与内置项同 id 但非 builtin 的项视为用户自定义，不能被删
        let mut custom = old_preset("gibs-himawari-ir");
        custom.builtin = false;
        custom.kind = SourceKind::Overlay;
        custom.name = "我的自定义".into();
        custom.template = "https://example.com/{z}/{x}/{y}.png".into();
        cfg.sources.push(custom);
        assert!(migrate(&mut cfg));
        assert_eq!(cfg.schema_version, CONFIG_SCHEMA_VERSION);
        // 3 个内置被删、1 个自定义保留；其余内置预设数量不变
        assert_eq!(cfg.sources.len(), builtin_sources().len() + 1);
        let kept: Vec<_> = cfg
            .sources
            .iter()
            .filter(|s| RETIRED_PRESETS_V10.contains(&s.id.as_str()))
            .collect();
        assert_eq!(kept.len(), 1);
        assert!(!kept[0].builtin);
        assert_eq!(kept[0].name, "我的自定义");
        assert_eq!(kept[0].template, "https://example.com/{z}/{x}/{y}.png");
        // 其余参考叠加层不受影响
        for id in ["esri-boundaries", "google-label-zh", "openrailway-global"] {
            assert!(cfg.sources.iter().any(|s| s.id == id));
        }
        // 再迁移一次不再变化（幂等）
        assert!(!migrate(&mut cfg));
    }

    #[test]
    fn retire_never_removes_custom_source_with_same_id() {
        let mut cfg = AppConfig {
            schema_version: 5,
            ..AppConfig::default()
        };
        let mut custom = old_preset("esri-light-gray");
        custom.builtin = false;
        cfg.sources.push(custom);
        assert!(migrate(&mut cfg));
        let s = cfg.sources.iter().find(|s| s.id == "esri-light-gray").unwrap();
        assert!(!s.builtin);
    }

    #[test]
    fn migrate_is_idempotent() {
        let mut cfg = AppConfig::default();
        assert!(!migrate(&mut cfg));
        let n = cfg.sources.len();
        cfg.schema_version = 1;
        assert!(migrate(&mut cfg));
        assert_eq!(cfg.sources.len(), n);
    }

    #[test]
    fn normalize_never_selects_overlay_as_basemap() {
        let cfg = AppConfig {
            active_source_id: "esri-boundaries".into(),
            ..AppConfig::default()
        };
        let cfg = normalize(cfg);
        assert_eq!(cfg.active_source_id, "default");
        assert_eq!(active_source(&cfg).unwrap().kind, SourceKind::Basemap);
    }

    #[test]
    fn source_by_id_rejects_unknown() {
        let cfg = AppConfig::default();
        assert!(source_by_id(&cfg, "not-there").is_err());
        assert_eq!(
            source_by_id(&cfg, "esri-boundaries").unwrap().kind,
            SourceKind::Overlay
        );
    }

    #[test]
    fn load_or_init_persists_normalized_active_source() {
        let dir = std::env::temp_dir().join(format!("maploom-cfg-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = AppConfig {
            active_source_id: "osm-hot".into(), // 指向已淘汰的预设
            ..AppConfig::default()
        };
        save(&dir, &cfg).unwrap();

        let loaded = load_or_init(&dir).unwrap();
        assert_eq!(loaded.active_source_id, "default");
        let text = std::fs::read_to_string(config_path(&dir)).unwrap();
        let on_disk: AppConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(on_disk.active_source_id, "default");
        assert_eq!(on_disk.sources.len(), builtin_sources().len());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn v12_upgrade_clears_stale_hydro_reference_cache() {
        let dir = std::env::temp_dir().join(format!("maploom-cfg-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = AppConfig {
            schema_version: 11,
            ..AppConfig::default()
        };
        save(&dir, &cfg).unwrap();
        let stale = cache_root(&dir).join(sanitize_id(crate::hydro::HYDRO_REF_SOURCE_ID));
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(stale.join("8_1_1.png"), b"x").unwrap();
        // 其它图源缓存不受影响
        let keep = cache_root(&dir).join(sanitize_id("esri-boundaries"));
        std::fs::create_dir_all(&keep).unwrap();
        std::fs::write(keep.join("8_1_1.png"), b"y").unwrap();

        let loaded = load_or_init(&dir).unwrap();
        assert_eq!(loaded.schema_version, CONFIG_SCHEMA_VERSION);
        assert!(!stale.exists(), "旧的水系参考缓存应清空");
        assert!(keep.exists(), "其它图源缓存不能误删");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hydro_reference_preset_matches_tile_filter_id() {
        let s = builtin_sources()
            .into_iter()
            .find(|s| s.id == crate::hydro::HYDRO_REF_SOURCE_ID)
            .expect("内置水系参考预设");
        assert_eq!(s.kind, SourceKind::Overlay);
        assert!(s
            .template
            .contains("Esri_Hydro_Reference_Overlay/MapServer/tile/{z}/{y}/{x}"));
    }
}
