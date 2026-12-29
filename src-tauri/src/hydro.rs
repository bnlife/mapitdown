// 「水系参考」叠加层瓦片后处理：只留水系，去掉行政边界与国名。
//
// Esri 的 World Hydro Reference Overlay 是单张融合栅格（MapServer 只有 1 个融合图层、
// 只能取 tile/{z}/{y}/{x}，没有子图层 / 导出接口可关图层），瓦片里同时烤进了：
//   - 水系：河流线条、湖泊填充（青/蓝色系，蓝通道 > 红通道）、水系名称（蓝灰色，同样 B > R）
//   - 行政边界：淡紫灰（R≈B、G 偏低，例如 199,178,199 / 148,128,148）→ B <= R
//   - 国名 / 地区名：中性灰（例如 80,80,80）→ B <= R
// 全球各缩放级别实测两类像素的蓝-红差几乎完全分离（<=0 与 >20 两簇），
// 因此按「B <= R 就置透明」剔除边界与国名，保留蓝青色系的水体、河流与水系文字。
// 路名/国名均被去掉；水系名（如 Yangtze / Dnieper）保留。

use std::io::Cursor;

/// 需要做「只留水系」后处理的图源 id（内置「水系参考（河流/湖泊）」）。
pub const HYDRO_REF_SOURCE_ID: &str = "esri-hydro-ref";

/// 对指定图源的瓦片做后处理；其它图源原样返回。
pub fn maybe_strip_non_water(source_id: &str, data: Vec<u8>) -> Vec<u8> {
    if source_id != HYDRO_REF_SOURCE_ID {
        return data;
    }
    match strip_non_water_png(&data) {
        Some(filtered) => filtered,
        None => {
            log::warn!("[hydro] 水系参考瓦片去边界失败，保留原图 ({}B)", data.len());
            data
        }
    }
}

/// 解码 PNG → 把非蓝青系像素（行政边界、国名）置透明 → 重新编码为 PNG。
/// 仅处理 RGBA8（Esri 该服务为 PNG32）；解码/编码失败返回 None，由调用方保留原图。
pub fn strip_non_water_png(data: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    let bytes = &mut buf[..info.buffer_size()];
    for px in bytes.chunks_exact_mut(4) {
        let (r, b, a) = (px[0], px[2], px[3]);
        // 边界紫灰（R≈B>G）与国名中性灰（R=G=B）都满足 B<=R；水系均为蓝青色 B>R。
        if a > 0 && b <= r {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 0;
        }
    }
    let mut out = Vec::with_capacity(data.len());
    {
        let mut encoder = png::Encoder::new(&mut out, info.width, info.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(bytes).ok()?;
        writer.finish().ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_rgba(w: u32, h: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
        let raw: Vec<u8> = pixels.iter().flatten().copied().collect();
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().unwrap();
        writer.write_image_data(&raw).unwrap();
        writer.finish().unwrap();
        out
    }

    fn decode_rgba(data: &[u8]) -> Vec<[u8; 4]> {
        let mut dec = png::Decoder::new(Cursor::new(data));
        dec.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = dec.read_info().unwrap();
        let mut buf = vec![0u8; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        buf[..info.buffer_size()]
            .chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect()
    }

    #[test]
    fn strips_mauve_boundaries_and_gray_country_names_keeps_blue_water() {
        let px = [
            [135, 188, 216, 255], // 河流蓝线 → 保留
            [217, 245, 247, 255], // 湖泊青色填充 → 保留
            [16, 32, 80, 255],    // 水系名深蓝 → 保留
            [199, 178, 199, 255], // 行政边界淡紫灰 → 去掉
            [148, 128, 148, 255], // 行政边界深紫灰 → 去掉
            [80, 80, 80, 255],    // 国名中性灰 → 去掉
        ];
        let png = encode_rgba(3, 2, &px);
        let out = strip_non_water_png(&png).expect("filter ok");
        let got = decode_rgba(&out);
        assert_eq!(got[0], px[0]);
        assert_eq!(got[1], px[1]);
        assert_eq!(got[2], px[2]);
        for p in &got[3..] {
            assert_eq!(p[3], 0, "非水系像素应透明: {:?}", p);
        }
    }

    #[test]
    fn transparent_pixels_stay_transparent_and_other_sources_untouched() {
        let px = [
            [0, 0, 0, 0],
            [255, 255, 255, 255], // 白色高光/泛白边界 → 去掉
            [96, 96, 160, 255],   // 水系蓝紫（R=G<B）→ 保留
            [130, 190, 220, 128], // 半透明水体 → 保留
        ];
        let png = encode_rgba(2, 2, &px);
        let got = decode_rgba(&strip_non_water_png(&png).unwrap());
        assert_eq!(got[0], [0, 0, 0, 0]);
        assert_eq!(got[1][3], 0);
        assert_eq!(got[2], px[2]);
        assert_eq!(got[3], px[3]);

        // 非目标图源不处理，字节保持不变
        let other = maybe_strip_non_water("esri-transportation", png.clone());
        assert_eq!(other, png);
        // 目标图源走过滤
        let filtered = maybe_strip_non_water(HYDRO_REF_SOURCE_ID, png.clone());
        assert_ne!(filtered, png);
        // 非 PNG 数据回退原样返回
        let garbage = vec![1u8, 2, 3, 4];
        assert_eq!(maybe_strip_non_water(HYDRO_REF_SOURCE_ID, garbage.clone()), garbage);
    }
}
