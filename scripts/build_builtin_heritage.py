#!/usr/bin/env python3
"""生成 Maploom 内置专题层「全国重点文物保护单位（OSM 收录部分）」的 GeoJSON。

数据来源：OpenStreetMap（许可 ODbL 1.0，需署名 "© OpenStreetMap contributors"）。
筛选口径：中国范围内，带 `protection_title` 含「全国重点文物保护单位 / 国家重点文物保护单位」，
或带规范编号 `ref:heritage:CN`（形如 1-0082-3-035）的要素；坐标取节点坐标或 way/relation 的中心点。

用法：
  python scripts/build_builtin_heritage.py                    # 在线请求 Overpass 并写出数据
  python scripts/build_builtin_heritage.py --input raw.json   # 复用已保存的 Overpass 响应

依赖：Python 3 标准库（urllib / json），无第三方包。
"""

from __future__ import annotations

import argparse
import collections
import json
import re
import sys
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_OUTPUT = ROOT / "src" / "data" / "builtin" / "heritage-cn-national.geojson"

OVERPASS_ENDPOINTS = [
    "https://overpass-api.de/api/interpreter",
    "https://overpass.kumi.systems/api/interpreter",
]

OVERPASS_QUERY = """
[out:json][timeout:180];
area["ISO3166-1"="CN"][boundary=administrative]->.cn;
(
  nwr["historic"="heritage"](area.cn);
  nwr["heritage"](area.cn);
  nwr["protection_title"~"全国重点文物保护单位|全国文物保护单位|国家级文物保护单位"](area.cn);
  nwr["ref:heritage:CN"](area.cn);
);
out center tags;
""".strip()

BATCH_BY_INDEX = {
    "1": "第一批", "2": "第二批", "3": "第三批", "4": "第四批",
    "5": "第五批", "6": "第六批", "7": "第七批", "8": "第八批",
}
BATCH_YEARS = [
    (1961, "第一批"), (1982, "第二批"), (1988, "第三批"), (1996, "第四批"),
    (2001, "第五批"), (2006, "第六批"), (2013, "第七批"), (2019, "第八批"),
]
YEAR_BY_BATCH = {b: y for y, b in BATCH_YEARS}

REF_RE = re.compile(r"^([1-8])-\d{4}-\d-\d{3}$")

# OSM 里沿用的旧分类名 → 现行六类
CATEGORY_ALIASES = {
    "古建筑及历史纪念建筑物": "古建筑",
    "革命遗址及革命纪念建筑物": "近现代重要史迹及代表性建筑",
    "石窟寺": "石窟寺及石刻",
}


def fetch_overpass() -> dict:
    body = urllib.parse.urlencode({"data": OVERPASS_QUERY}).encode("utf-8")
    last_err: Exception | None = None
    for url in OVERPASS_ENDPOINTS:
        try:
            req = urllib.request.Request(
                url,
                data=body,
                headers={
                    "User-Agent": "MaploomResearch/0.1 (heritage-layer-build)",
                    "Accept": "application/json",
                },
            )
            with urllib.request.urlopen(req, timeout=200) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except Exception as e:  # noqa: BLE001 - 换镜像重试
            last_err = e
            print(f"Overpass 请求失败（{url}）：{e}", file=sys.stderr)
    raise SystemExit(f"所有 Overpass 镜像均不可用：{last_err}")


def pick_name(tags: dict) -> str:
    for key in ("name:zh-Hans", "name:zh", "name", "name:en"):
        v = (tags.get(key) or "").strip()
        if v:
            return v
    return ""


def coords_of(el: dict) -> tuple[float, float] | None:
    if "lat" in el and "lon" in el:
        return float(el["lon"]), float(el["lat"])
    c = el.get("center") or {}
    if "lat" in c and "lon" in c:
        return float(c["lon"]), float(c["lat"])
    return None


def batch_of(ref: str | None, date: str | None, since: str | None) -> tuple[str | None, int | None]:
    if ref:
        m = REF_RE.match(ref)
        if m:
            batch = BATCH_BY_INDEX[m.group(1)]
            return batch, YEAR_BY_BATCH[batch]
    year: int | None = None
    for raw in (date, since):
        if raw and re.match(r"^\d{4}", raw):
            year = int(raw[:4])
            break
    if year is None:
        return None, None
    for y, b in BATCH_YEARS:
        if year <= y:
            return b, year
    return None, year


def is_national(tags: dict) -> bool:
    pt = tags.get("protection_title", "")
    ref = (tags.get("ref:heritage:CN") or "").strip()
    return (
        "全国重点文物保护单位" in pt
        or "国家重点文物保护单位" in pt
        or bool(REF_RE.match(ref))
    )


def transform(raw: dict) -> list[dict]:
    features: list[dict] = []
    for el in raw.get("elements", []):
        tags = el.get("tags") or {}
        if not is_national(tags):
            continue
        name = pick_name(tags)
        if not name:
            continue
        xy = coords_of(el)
        if not xy:
            continue
        lon, lat = xy
        # 覆盖大陆、海南与南海诸岛
        if not (73.0 <= lon <= 136.5 and 3.0 <= lat <= 54.5):
            continue

        ref = (tags.get("ref:heritage:CN") or "").strip() or None
        batch, year = batch_of(ref, tags.get("ncha:inscription_date"), tags.get("heritage:since"))
        category = (tags.get("ncha:type") or "").strip()
        category = CATEGORY_ALIASES.get(category, category) or None
        operator = tags.get("heritage:operator", "")
        pt = tags.get("protection_title", "")
        world_heritage = ("世界遗产" in pt) or ("whc" in operator)

        props: dict[str, object] = {"name": name}
        if tags.get("name:en"):
            props["name_en"] = tags["name:en"]
        if category:
            props["category"] = category
        if batch:
            props["batch"] = batch
        if year:
            props["year"] = year
        if ref:
            props["ref"] = ref
        if world_heritage:
            props["world_heritage"] = True
        if tags.get("wikidata"):
            props["wikidata"] = tags["wikidata"]
        props["osm"] = f"{el['type']}/{el['id']}"
        props["source"] = "OpenStreetMap"

        features.append({
            "type": "Feature",
            "id": f"{el['type']}/{el['id']}",
            "geometry": {"type": "Point", "coordinates": [round(lon, 6), round(lat, 6)]},
            "properties": props,
        })

    # 批次 → 编号 → 名称，保证输出稳定可复现
    batch_order = {b: i for i, (_, b) in enumerate(BATCH_YEARS)}
    features.sort(
        key=lambda f: (
            batch_order.get(f["properties"].get("batch"), 99),
            f["properties"].get("ref", ""),
            f["properties"]["name"],
            f["id"],
        )
    )
    return features


def main() -> None:
    ap = argparse.ArgumentParser(description="生成内置「全国重点文物保护单位」GeoJSON")
    ap.add_argument("--input", type=Path, help="已保存的 Overpass JSON 响应；缺省则在线请求")
    ap.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    args = ap.parse_args()

    raw = json.loads(args.input.read_text(encoding="utf-8")) if args.input else fetch_overpass()
    features = transform(raw)
    if not features:
        raise SystemExit("没有筛选出任何要素，请检查输入数据")

    fc = {"type": "FeatureCollection", "features": features}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(
        json.dumps(fc, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )

    cats = collections.Counter(f["properties"].get("category", "未分类") for f in features)
    batches = collections.Counter(f["properties"].get("batch", "未知批次") for f in features)
    print(f"已写入 {args.output}（{len(features)} 个点，{args.output.stat().st_size} 字节）")
    print("批次：", dict(sorted(batches.items(), key=lambda kv: (kv[0] == "未知批次", kv[0]))))
    print("类别：", cats.most_common())
    print("含世界遗产标记：", sum(1 for f in features if f["properties"].get("world_heritage")))


if __name__ == "__main__":
    main()
