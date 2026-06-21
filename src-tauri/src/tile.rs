// tile.rs — 瓦片获取（阶段2：方案B）
// 职责：前端通过 get_tile 命令要瓦片 → 这里按 M1 逻辑返回字节
// M1 顺序：① 查缓存 → ② 未命中拉源站 → ③ 拉失败用旧缓存兜底 → ④ 真没有返回空
//
// 缓存路径：由 config.rs 统一管理，放在 Tauri app_data_dir/cache/tiles/{z}/{x}/{y}.jpg
// 源站 URL 模板由 config.rs 提供，形如 ".../tile/{z}/{y}/{x}"（ArcGIS 是 z/y/x）

use std::path::PathBuf;

/// 拉一张瓦片，返回字节。空 Vec 表示彻底拿不到（前端会得到空瓦片）。
///
/// `data_dir` 是 Tauri app_data_dir，用于定位缓存目录。
/// `source_template` 是图源 URL 模板，含 `{z}/{y}/{x}` 占位符。
pub async fn fetch_tile(
    z: u32,
    x: u32,
    y: u32,
    source_template: &str,
    data_dir: &PathBuf,
) -> Vec<u8> {
    let cache_path = crate::config::tile_cache_path(data_dir, z, x, y);

    // ① 先查缓存
    match std::fs::read(&cache_path) {
        Ok(data) => {
            log::info!(
                "[tile] 命中缓存 z={} x={} y={} ({} 字节)",
                z, x, y, data.len()
            );
            return data;
        }
        Err(_) => {} // 没缓存，继续
    }

    // ② 拉源站
    let url = render_template(source_template, z, x, y);
    log::info!(
        "[tile] 缓存未命中，拉源站 z={} x={} y={}: {}",
        z, x, y, url
    );

    match reqwest::get(&url).await {
        Ok(resp) if resp.status().is_success() => match resp.bytes().await {
            Ok(bytes) => {
                let data = bytes.to_vec();
                if data.is_empty() {
                    log::warn!("[tile] 源站返回空响应 z={} x={} y={}", z, x, y);
                    return vec![];
                }
                // 写缓存（失败忽略）
                if let Err(e) = write_cache(&cache_path, &data) {
                    log::error!("[tile] 写缓存失败 z={} x={} y={}: {}", z, x, y, e);
                }
                log::info!(
                    "[tile] 源站拉取成功 z={} x={} y={} ({} 字节)",
                    z, x, y, data.len()
                );
                return data;
            }
            Err(e) => {
                log::error!(
                    "[tile] 读响应体失败 z={} x={} y={}: {}",
                    z, x, y, e
                );
            }
        },
        Ok(resp) => {
            log::error!(
                "[tile] 源站返回非 2xx z={} x={} y={}: {}",
                z, x, y, resp.status()
            );
        }
        Err(e) => {
            log::error!(
                "[tile] 源站请求失败 z={} x={} y={}: {}",
                z, x, y, e
            );
        }
    }

    // ③ 源站失败且无缓存
    log::warn!(
        "[tile] 源站失败且无缓存 z={} x={} y={}: 返回空",
        z, x, y
    );
    vec![]
}

/// 把 URL 模板的 {z}/{y}/{x} 替换成实际值。
fn render_template(template: &str, z: u32, x: u32, y: u32) -> String {
    template
        .replace("{z}", &z.to_string())
        .replace("{y}", &y.to_string())
        .replace("{x}", &x.to_string())
}

fn write_cache(path: &PathBuf, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_render_template_arcgis_zyx() {
        // ArcGIS 是 z/y/x 顺序
        let url = render_template(
            "https://server.arcgisonline.com/.../tile/{z}/{y}/{x}",
            5,
            10,
            20,
        );
        assert_eq!(url, "https://server.arcgisonline.com/.../tile/5/20/10");
    }

    #[test]
    fn test_render_template_standard_zxy() {
        let url = render_template("https://example.com/{z}/{x}/{y}.png", 3, 4, 5);
        assert_eq!(url, "https://example.com/3/4/5.png");
    }
}
