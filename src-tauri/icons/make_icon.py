"""Generate Maploom app icon (1024x1024 PNG) — folded map + location pin on teal/navy atlas background."""
import math
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

S = 2                 # supersample factor
N = 1024 * S          # working canvas size
OUT = 1024            # final size


def p(x, y):
    return (x * S, y * S)


def lerp(c1, c2, t):
    return tuple(int(round(c1[i] + (c2[i] - c1[i]) * t)) for i in range(3))


def catmull_rom(points, samples=24):
    pts = [points[0]] + list(points) + [points[-1]]
    out = []
    for i in range(1, len(pts) - 2):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[i + 1], pts[i + 2]
        for j in range(samples):
            t = j / samples
            t2, t3 = t * t, t * t * t
            x = 0.5 * ((2 * p1[0]) + (-p0[0] + p2[0]) * t + (2 * p0[0] - 5 * p1[0] + 4 * p2[0] - p3[0]) * t2 + (-p0[0] + 3 * p1[0] - 3 * p2[0] + p3[0]) * t3)
            y = 0.5 * ((2 * p1[1]) + (-p0[1] + p2[1]) * t + (2 * p0[1] - 5 * p1[1] + 4 * p2[1] - p3[1]) * t2 + (-p0[1] + 3 * p1[1] - 3 * p2[1] + p3[1]) * t3)
            out.append((x, y))
    out.append(points[-1])
    return out


def rot_ellipse_layer(size, cx, cy, rx, ry, angle, width, color):
    """Draw a rotated ellipse outline onto a transparent layer."""
    pad = int(max(rx, ry) * 2 + 16)
    tile = Image.new("RGBA", (pad * 2, pad * 2), (0, 0, 0, 0))
    td = ImageDraw.Draw(tile)
    td.ellipse([pad - rx, pad - ry, pad + rx, pad + ry], outline=color, width=width)
    tile = tile.rotate(angle, resample=Image.BICUBIC, expand=False)
    layer = Image.new("RGBA", size, (0, 0, 0, 0))
    layer.alpha_composite(tile, (int(cx - pad), int(cy - pad)))
    return layer


def main():
    # ---------- background gradient ----------
    yy, xx = np.mgrid[0:N, 0:N].astype(np.float32)
    t = (xx + yy) / (2 * (N - 1))
    c1 = np.array([18, 165, 148], dtype=np.float32)   # teal
    c2 = np.array([14, 116, 144], dtype=np.float32)   # cyan-700
    c3 = np.array([8, 57, 96], dtype=np.float32)      # deep navy
    img_arr = np.zeros((N, N, 4), dtype=np.float32)
    m1 = np.clip(t / 0.55, 0, 1)[..., None]
    m2 = np.clip((t - 0.55) / 0.45, 0, 1)[..., None]
    rgb = (c1 * (1 - m1) + c2 * m1) * (1 - m2) + c3 * m2
    img_arr[..., :3] = rgb
    img_arr[..., 3] = 255
    bg = Image.fromarray(img_arr.astype(np.uint8), "RGBA")

    # soft top-left glow
    glow = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    gd.ellipse([p(-260, -320), p(620, 380)], fill=(255, 255, 255, 26))
    glow = glow.filter(ImageFilter.GaussianBlur(120 * S))
    bg.alpha_composite(glow)

    # ---------- topographic contour lines ----------
    contours = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    for i, (rx, ry) in enumerate([(120, 78), (188, 122), (258, 168), (330, 214), (404, 262)]):
        layer = rot_ellipse_layer((N, N), *p(892, 884), rx * S, ry * S, -20, 3 * S, (255, 255, 255, 34))
        contours.alpha_composite(layer)
    for i, (rx, ry) in enumerate([(90, 60), (150, 100), (214, 142), (282, 188)]):
        layer = rot_ellipse_layer((N, N), *p(130, 88), rx * S, ry * S, -20, 3 * S, (255, 255, 255, 26))
        contours.alpha_composite(layer)

    # ---------- rounded square mask ----------
    margin, radius = 30, 228
    mask = Image.new("L", (N, N), 0)
    ImageDraw.Draw(mask).rounded_rectangle([p(margin, margin), p(1024 - margin, 1024 - margin)], radius=radius * S, fill=255)

    bg.alpha_composite(contours)
    # clip to rounded square
    bg.putalpha(Image.composite(bg.getchannel("A"), Image.new("L", (N, N), 0), mask))

    # ---------- folded map ----------
    x0, x1, x2, x3 = 158, 394, 630, 866
    ty0, ty1, ty2, ty3 = 372, 308, 372, 308
    by0, by1, by2 = 738, 674, 738
    p1 = [p(x0, ty0), p(x1, ty1), p(x1, by1), p(x0, by0)]
    p2 = [p(x1, ty1), p(x2, ty2), p(x2, by2), p(x1, by1)]
    p3 = [p(x2, ty2), p(x3, ty3), p(x3, ty3 + (by2 - ty2)), p(x2, by2)]
    all_map = [p(x0, ty0), p(x1, ty1), p(x2, ty2), p(x3, ty3),
               p(x3, ty3 + (by2 - ty2)), p(x2, by2), p(x1, by1), p(x0, by0)]

    # map drop shadow
    sh = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    sd = ImageDraw.Draw(sh)
    shadow_pts = [(x + 2 * S, y + 22 * S) for x, y in all_map]
    sd.polygon(shadow_pts, fill=(3, 22, 38, 120))
    sh = sh.filter(ImageFilter.GaussianBlur(20 * S))
    bg.alpha_composite(sh)

    map_layer = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    md = ImageDraw.Draw(map_layer)
    md.polygon(p1, fill=(240, 247, 251, 255))
    md.polygon(p2, fill=(255, 255, 255, 255))
    md.polygon(p3, fill=(224, 238, 246, 255))

    # fold shading near creases (soft vertical strips)
    fold = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    fd = ImageDraw.Draw(fold)
    fd.line([p(x1, ty1), p(x1, by1)], fill=(15, 45, 70, 46), width=4 * S)
    fd.line([p(x2, ty2), p(x2, by2)], fill=(15, 45, 70, 40), width=4 * S)
    # bottom weight on panel 3
    fold = fold.filter(ImageFilter.GaussianBlur(1.6 * S))
    map_layer.alpha_composite(fold)

    # route on map
    route = catmull_rom([(244, 672), (332, 618), (424, 566), (504, 598), (566, 590), (646, 556)], samples=28)
    route_px = [p(x, y) for x, y in route]
    rd = ImageDraw.Draw(map_layer)
    # white casing
    rd.line(route_px, fill=(255, 255, 255, 255), width=30 * S, joint="curve")
    for pt in (route_px[0], route_px[-1]):
        rd.ellipse([pt[0] - 15 * S, pt[1] - 15 * S, pt[0] + 15 * S, pt[1] + 15 * S], fill=(255, 255, 255, 255))
    # blue route
    rd.line(route_px, fill=(14, 165, 233, 255), width=17 * S, joint="curve")
    # start dot
    sx, sy = route_px[0]
    rd.ellipse([sx - 24 * S, sy - 24 * S, sx + 24 * S, sy + 24 * S], fill=(14, 165, 233, 255))
    rd.ellipse([sx - 9 * S, sy - 9 * S, sx + 9 * S, sy + 9 * S], fill=(255, 255, 255, 255))

    # clip map layer to map polygon (keeps route inside edges)
    mapmask = Image.new("L", (N, N), 0)
    ImageDraw.Draw(mapmask).polygon(all_map, fill=255)
    map_layer.putalpha(Image.composite(map_layer.getchannel("A"), Image.new("L", (N, N), 0), mapmask))
    bg.alpha_composite(map_layer)

    # ---------- location pin ----------
    cx, cy, R, L = 642, 372, 104, 206
    theta = math.acos(R / L)
    pts = []
    start = math.radians(90) + theta
    end = math.radians(90) - theta + 2 * math.pi
    steps = 90
    for i in range(steps + 1):
        a = start + (end - start) * i / steps
        pts.append(p(cx + R * math.cos(a), cy + R * math.sin(a)))
    tip = p(cx, cy + L)
    pts.append(tip)

    # pin shadow
    psh = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    psd = ImageDraw.Draw(psh)
    psd.polygon([(x + 4 * S, y + 18 * S) for x, y in pts], fill=(3, 22, 38, 105))
    psh = psh.filter(ImageFilter.GaussianBlur(15 * S))
    bg.alpha_composite(psh)

    # pin gradient fill via mask
    pinmask = Image.new("L", (N, N), 0)
    ImageDraw.Draw(pinmask).polygon(pts, fill=255)
    top = np.array([255, 146, 124], dtype=np.float32)   # coral
    bot = np.array([224, 58, 74], dtype=np.float32)     # deep rose
    yy2, xx2 = np.mgrid[0:N, 0:N].astype(np.float32)
    tt = np.clip((yy2 - (cy - R) * S) / ((L + R) * S), 0, 1)[..., None]
    pin_arr = np.zeros((N, N, 4), dtype=np.float32)
    pin_arr[..., :3] = top * (1 - tt) + bot * tt
    pin_arr[..., 3] = 255
    pin_img = Image.fromarray(pin_arr.astype(np.uint8), "RGBA")
    pin_img.putalpha(pinmask)

    # subtle top highlight on pin
    hl = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    hd = ImageDraw.Draw(hl)
    hd.ellipse([p(cx - 66, cy - 82), p(cx + 44, cy - 10)], fill=(255, 255, 255, 45))
    hl = hl.filter(ImageFilter.GaussianBlur(10 * S))
    hl.putalpha(Image.composite(hl.getchannel("A"), Image.new("L", (N, N), 0), pinmask))
    pin_img.alpha_composite(hl)
    bg.alpha_composite(pin_img)

    # inner white circle
    d = ImageDraw.Draw(bg)
    ir = 40
    d.ellipse([p(cx - ir, cy - ir), p(cx + ir, cy + ir)], fill=(255, 255, 255, 255))

    # ---------- downsample & save ----------
    out = bg.resize((OUT, OUT), Image.LANCZOS)
    import os
    out.save(os.path.join(os.path.dirname(os.path.abspath(__file__)), "icon-source.png"))
    print("saved", out.size)
    # 生成 icns / ico / 各尺寸 png：
    #   npx tauri icon src-tauri/icons/icon-source.png


if __name__ == "__main__":
    main()
