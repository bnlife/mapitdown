// sources/_template.rs — 数据源模板文件（不参与编译，纯参考）
//
// 用途：新增数据源时复制此文件、改文件名、按《接口字典.md》填业务逻辑。
// 使用步骤：
//   1. 复制本文件为 sources/新源名.rs
//   2. 在 sources/mod.rs 加 `pub mod 新源名;`
//   3. 全局替换 TemplateSource → 新源名 Source（如 XxxSource）
//   4. 按《接口字典.md》第五部分新增一节，定义 category 清单和特殊规则
//   5. 按《接口字典.md》第六部分 checklist 逐项确认
//   6. 在 src-tauri/tests/ 下加集成测试
//   7. 跑 cargo test 全绿
//
// 本模板覆盖 DataSource trait 的标准实现。两种解析形态：
//   - GeoJSON 型：读 .geojson 文件，调 geojson_collection_to_features（见 mediterranean.rs）
//   - Shapefile 型：读 .shp 文件，调 shapefile::Reader（见 natural_earth.rs / chgis.rs）
// 按你的数据源选一种，删掉另一种的注释块。

use crate::models::{Bbox, Feature, FeatureKind};
use crate::sources::{geometry_intersects_bbox, DataSource};
// GeoJSON 型额外需要：
//   use crate::sources::{feature_year_match, geojson_collection_to_features};
//   use crate::geom::geojson_feature_to_feature;
// Shapefile 型额外需要：
//   use crate::sources::natural_earth::shape_to_geometry;
//   use std::io::BufReader;
use std::path::{Path, PathBuf};

// ============================================================================
// 底层解析函数（供测试用黄金样本调）
// ============================================================================

/// 解析单个数据文件为 Feature 列表。
/// kind 由调用方指定（按 D-04 规则）。
///
/// TODO: 按数据源文件格式实现。两种形态选一：
///
/// 【GeoJSON 型】读文件 → serde_json 解析成 FeatureCollection → 调 geojson_collection_to_features
///   参考 mediterranean.rs 的 parse_mediterranean_geojson
///
/// 【Shapefile 型】shapefile::Reader::from_path → iter_shapes_and_records → shape_to_geometry
///   参考 natural_earth.rs 的 parse_ne_shapefile
///   如需 GBK 编码，参考 chgis.rs 的 open_shapefile
pub fn parse_template_file(
    _path: &str,
    _kind: FeatureKind,
    // Shapefile 型如需时期过滤字段，加 start_key/end_key 参数（参考 chgis.rs）
) -> Result<Vec<Feature>, String> {
    todo!("按《接口字典》D-03 实现：读文件 → 翻译成 Vec<Feature>")
}

// ============================================================================
// TemplateSource：DataSource trait 实现
// ============================================================================

/// 数据源 struct。
/// 按 D-05 约定：持有 data_dir，不持有其他状态。
pub struct TemplateSource {
    data_dir: PathBuf,
}

/// 图层定义（参考 chgis.rs 的 ChgisLayer，把元数据集中定义）。
/// 如果图层少且简单，也可以用 const 数组（参考 natural_earth.rs 的 NE_DATASETS）。
// pub struct TemplateLayer {
//     pub key: &'static str,
//     pub label: &'static str,
//     pub rel_path: &'static str,
//     pub kind: FeatureKind,
//     pub start_key: &'static str,  // 如需时期过滤
//     pub end_key: &'static str,
// }

impl TemplateSource {
    /// 构造方法。按 D-05 约定：接收 &Path，存成 PathBuf。
    pub fn new(data_dir: &Path) -> Self {
        TemplateSource {
            data_dir: data_dir.to_path_buf(),
        }
    }

    /// 按 key 查图层定义（参考 chgis.rs 的 find_layer）。
    /// 如果用 const 数组，可以改成内联查找（参考 natural_earth.rs）。
    // pub fn find_layer(&self, category: &str) -> Option<&'static TemplateLayer> {
    //     todo!()
    // }
}

/// category 清单：(key, 中文标签)
/// TODO: 按《接口字典》第五部分新增一节定义。
/// key 必须稳定（前端可能硬编码），中文标签用于文件树展示。
const TEMPLATE_DATASETS: &[(&str, &str)] = &[
    // ("key", "中文标签"),
];

impl DataSource for TemplateSource {
    fn categories(&self) -> Vec<(&str, &str)> {
        TEMPLATE_DATASETS.iter().copied().collect()
    }

    fn get_features(
        &self,
        category: &str,
        bbox: &Bbox,
        period: Option<i64>,
    ) -> Result<Vec<Feature>, String> {
        // 1. 验证 category 合法（D-03 约定）
        let valid = TEMPLATE_DATASETS.iter().any(|(k, _)| *k == category);
        if !valid {
            return Err(format!("[template] 未知 category: {}", category));
        }

        // 2. 定位文件路径
        //    TODO: 按 category 构造文件路径
        let _path = self.data_dir.join("todo.geojson");
        let path_str = _path
            .to_str()
            .ok_or_else(|| "[template] 路径包含非法 UTF-8".to_string())?;

        // 3. 确定 kind（按 D-04 规则）
        //    Polygon/MultiPolygon → Territory，其余 → Normal
        //    例外：如 CHGIS prefectures 是点但 Territory，按业务规则标注
        let kind = todo!("按 D-04 规则确定 kind");

        // 4. 调底层解析函数
        let mut features = parse_template_file(path_str, kind)?;

        // 5. 时期过滤（如需要）
        //    NE：忽略 period
        //    地中海 political：调 feature_year_match（容差 200）
        //    CHGIS：调 geom::feature_in_period（容差 200）
        if let Some(_target_year) = period {
            // TODO: 如需时期过滤，在此实现。参考 chgis.rs 或 mediterranean.rs
        }

        // 6. bbox 空间过滤（D-03 约定：必须做）
        let filtered: Vec<Feature> = features
            .into_iter()
            .filter(|f| geometry_intersects_bbox(&f.geometry, bbox))
            .collect();

        Ok(filtered)
    }
}
