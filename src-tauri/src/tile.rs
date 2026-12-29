// 瓦片下载管线。
// 老项目逻辑（M1 四级降级）在这里重新实现，代码另写：
//   ① 查缓存 → 命中直接返回
//   ② 未命中按模板渲染 URL → 拉源站 → 成功后写缓存
//   ③ 源站失败 → 尝试旧缓存兜底（老项目注释里提到但没实现，这里补上）
//   ④ 彻底拿不到 → 返回空，前端按空瓦片处理
// 额外补强：请求超时、同瓦片并发去重、模板占位符校验。
// 多图源并存：fetch 接收具体的 TileSource，缓存路径按图源 id 分目录，天然隔离。

use crate::config::{cache_root, sanitize_id, tile_cache_path, TileSource};
use crate::error::{AppError, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(12);

/// 同瓦片并发去重：key 相同则共享一次网络请求，避免地图快速缩放时打爆源站。
type InFlight = Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>;

pub struct TilePipeline {
    data_dir: PathBuf,
    client: reqwest::Client,
    in_flight: InFlight,
}

impl TilePipeline {
    pub fn new(data_dir: PathBuf) -> Self {
        let client = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent("Maploom/0.1 (raster tile workbench)")
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        TilePipeline {
            data_dir,
            client,
            in_flight: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// 取一张瓦片。空 Vec 表示彻底拿不到。
    /// 缓存命中即返回；未命中拉源站；失败回退旧缓存。
    pub async fn fetch(&self, z: u32, x: u32, y: u32, source: &TileSource) -> Vec<u8> {
        let path = tile_cache_path(&self.data_dir, &source.id, z, x, y);

        // ① 缓存命中
        if let Some(data) = read_cached(&path) {
            log::debug!("[tile] 缓存命中 {}/{}/{} ({}B)", z, x, y, data.len());
            return data;
        }

        // 同瓦片串行化，防止重复请求（key 含图源 id，不同源互不阻塞）
        let key = format!("{}:{}/{}/{}", source.id, z, x, y);
        let guard = {
            let mut map = self.in_flight.lock().await;
            map.entry(key.clone())
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };
        let _lock = guard.lock().await;

        // 拿到锁后二次查缓存（可能刚被前一个请求写入）
        if let Some(data) = read_cached(&path) {
            return data;
        }

        // ② 拉源站
        let url = match render_template(&source.template, z, x, y) {
            Ok(u) => u,
            Err(e) => {
                log::error!("[tile] 模板无效: {}", e);
                self.release(&key).await;
                return vec![];
            }
        };
        log::debug!("[tile] 拉源站 {}/{}/{} → {}", z, x, y, url);

        let result = match self.download(&url).await {
            Ok(data) if !data.is_empty() => {
                // 水系参考是单张融合栅格：写入缓存前按颜色剔除非水系像素（行政边界、国名）。
                let data = crate::hydro::maybe_strip_non_water(&source.id, data);
                if let Err(e) = write_cache(&path, &data) {
                    log::warn!("[tile] 写缓存失败: {}", e);
                }
                log::debug!("[tile] 成功 {}/{}/{} ({}B)", z, x, y, data.len());
                Some(data)
            }
            Ok(_) => {
                log::warn!("[tile] 源站空响应 {}/{}/{}", z, x, y);
                None
            }
            Err(e) => {
                log::warn!("[tile] 源站失败 {}/{}/{}: {}", z, x, y, e);
                None
            }
        };
        if let Some(data) = result {
            self.release(&key).await;
            return data;
        }

        // ③ 旧缓存兜底
        if let Ok(data) = std::fs::read(&path) {
            if !data.is_empty() {
                log::info!("[tile] 用旧缓存兜底 {}/{}/{}", z, x, y);
                self.release(&key).await;
                return data;
            }
        }

        // ④ 空
        log::warn!("[tile] 无缓存且源站失败，返回空 {}/{}/{}", z, x, y);
        self.release(&key).await;
        vec![]
    }

    async fn download(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|e| AppError::Network(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(AppError::Network(format!("HTTP {}", resp.status())));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| AppError::Network(e.to_string()))?;
        Ok(bytes.to_vec())
    }

    async fn release(&self, key: &str) {
        let mut map = self.in_flight.lock().await;
        map.remove(key);
    }
}

/// 把 {z}/{x}/{y} 替换成实际值。顺序由模板自身决定（ArcGIS 常为 {z}/{y}/{x}）。
pub fn render_template(template: &str, z: u32, x: u32, y: u32) -> Result<String> {
    if template.trim().is_empty() {
        return Err(AppError::Invalid("图源 URL 模板为空".into()));
    }
    if !template.contains("{z}") {
        return Err(AppError::Invalid("图源 URL 模板缺少 {z} 占位符".into()));
    }
    Ok(template
        .replace("{z}", &z.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string()))
}

/// 读取缓存文件；空文件视为未命中（避免把失败响应当缓存）。
fn read_cached(path: &Path) -> Option<Vec<u8>> {
    let data = std::fs::read(path).ok()?;
    if data.is_empty() {
        None
    } else {
        Some(data)
    }
}

fn write_cache(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // 先写临时文件再原子替换，避免半张瓦片被读到。
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// 统计单个图源缓存占用（字节、文件数）。
pub fn cache_stats(data_dir: &Path, source_id: &str) -> (u64, u64) {
    let root = cache_root(data_dir).join(sanitize_id(source_id));
    let mut total = 0u64;
    let mut count = 0u64;
    walk(&root, &mut total, &mut count);
    (total, count)
}

/// 按图源列出缓存明细，供「多源合计」统计；字节数多的排前面。
pub fn cache_breakdown(data_dir: &Path) -> Vec<(String, u64, u64)> {
    let root = cache_root(data_dir);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return vec![];
    };
    let mut out: Vec<(String, u64, u64)> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let (bytes, files) = cache_stats(data_dir, &id);
            (id, bytes, files)
        })
        .filter(|(_, _, files)| *files > 0)
        .collect();
    out.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    out
}

fn walk(dir: &Path, total: &mut u64, count: &mut u64) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk(&p, total, count);
        } else if let Ok(meta) = entry.metadata() {
            *total += meta.len();
            *count += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_arcgis_zyx_order() {
        let url = render_template(
            "https://server.arcgisonline.com/.../tile/{z}/{y}/{x}",
            5,
            10,
            20,
        )
        .unwrap();
        assert_eq!(url, "https://server.arcgisonline.com/.../tile/5/20/10");
    }

    #[test]
    fn template_standard_zxy_order() {
        let url = render_template("https://example.com/{z}/{x}/{y}.png", 3, 4, 5).unwrap();
        assert_eq!(url, "https://example.com/3/4/5.png");
    }

    #[test]
    fn template_query_style_order() {
        let url = render_template("https://x/vt?lyrs=s&x={x}&y={y}&z={z}", 4, 12, 6).unwrap();
        assert_eq!(url, "https://x/vt?lyrs=s&x=12&y=6&z=4");
    }

    #[test]
    fn template_requires_z_placeholder() {
        assert!(render_template("https://example.com/static.png", 1, 2, 3).is_err());
    }

    #[test]
    fn template_repeats_placeholders() {
        // 「全球地形」的 maps-for-free 路径里 {z} 与 {y} 各出现两次。
        let url = render_template(
            "https://maps-for-free.com/layer/relief/z{z}/row{y}/{z}_{x}-{y}.jpg",
            6,
            56,
            24,
        )
        .unwrap();
        assert_eq!(
            url,
            "https://maps-for-free.com/layer/relief/z6/row24/6_56-24.jpg"
        );
    }

    #[test]
    fn cache_path_separates_sources() {
        let root = PathBuf::from("/tmp/maploom-test");
        let a = tile_cache_path(&root, "osm", 3, 4, 5);
        let b = tile_cache_path(&root, "arcgis", 3, 4, 5);
        assert_ne!(a, b);
        assert!(a.to_string_lossy().contains("osm"));
    }

    #[test]
    fn breakdown_on_missing_dir_is_empty() {
        assert!(cache_breakdown(Path::new("/tmp/maploom-does-not-exist")).is_empty());
    }

    #[test]
    fn read_cached_handles_missing_and_empty_files() {
        let dir = std::env::temp_dir().join(format!("maploom-cache-{}", uuid::Uuid::new_v4()));
        let path = dir.join("y.tile");
        assert!(read_cached(&path).is_none());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, b"tile-bytes").unwrap();
        assert_eq!(read_cached(&path).unwrap(), b"tile-bytes");
        // 空文件不算命中（避免把失败响应当缓存）
        std::fs::write(&path, b"").unwrap();
        assert!(read_cached(&path).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
