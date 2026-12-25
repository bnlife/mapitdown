// 内置专题数据层：元数据、按需解析、工程持久化时的「只存引用」处理。
// 数据集文件由 scripts/build_builtin_heritage.py 生成，静态打包进应用。

import heritageCnNationalRaw from '@/data/builtin/heritage-cn-national.geojson?raw'
import type { FeatureCollection, MapLayer } from '@/types'

export interface BuiltinDataset {
  id: string
  /** 菜单分组名（如「文物古迹」） */
  group: string
  name: string
  /** 菜单里的简短说明 */
  description: string
  /** 数据来源与许可署名，随图层持久化并显示在界面 */
  attribution: string
  /** 默认点位颜色 */
  color: string
  featureCount: number
  load: () => Promise<FeatureCollection>
}

const RAW: Record<string, string> = {
  'heritage-cn-national': heritageCnNationalRaw,
}

export const BUILTIN_DATASETS: BuiltinDataset[] = [
  {
    id: 'heritage-cn-national',
    group: '文物古迹',
    name: '全国重点文物保护单位',
    description: 'OSM 已收录 · 含批次与类别',
    attribution: '© OpenStreetMap contributors · ODbL 1.0',
    color: '#c2410c',
    featureCount: 562,
    load: async () => JSON.parse(RAW['heritage-cn-national']) as FeatureCollection,
  },
]

const cache = new Map<string, FeatureCollection>()

export function findBuiltin(id: string | undefined | null): BuiltinDataset | undefined {
  if (!id) return undefined
  return BUILTIN_DATASETS.find((d) => d.id === id)
}

/** 按 id 读取数据集（同一会话内缓存解析结果）。 */
export async function loadBuiltin(id: string): Promise<FeatureCollection | null> {
  const meta = findBuiltin(id)
  if (!meta) return null
  const hit = cache.get(id)
  if (hit) return hit
  const fc = await meta.load()
  cache.set(id, fc)
  return fc
}

function visitCoords(coords: unknown, fn: (lng: number, lat: number) => void): void {
  if (!Array.isArray(coords)) return
  if (typeof coords[0] === 'number' && typeof coords[1] === 'number') {
    fn(coords[0], coords[1])
    return
  }
  for (const c of coords) visitCoords(c, fn)
}

/** 计算 FeatureCollection 的经纬度包围盒（只读遍历，不改动要素）。 */
export function collectionBbox(fc: FeatureCollection): [number, number, number, number] | undefined {
  let minX = Infinity
  let minY = Infinity
  let maxX = -Infinity
  let maxY = -Infinity
  for (const f of fc.features) {
    const geom = f.geometry as { coordinates?: unknown } | undefined
    if (!geom) continue
    visitCoords(geom.coordinates, (x, y) => {
      if (!Number.isFinite(x) || !Number.isFinite(y)) return
      if (x < minX) minX = x
      if (y < minY) minY = y
      if (x > maxX) maxX = x
      if (y > maxY) maxY = y
    })
  }
  if (!Number.isFinite(minX) || !Number.isFinite(minY)) return undefined
  return [minX, minY, maxX, maxY]
}

/** 保存工程/任务前调用：内置图层的要素不写入任务文件，只保留 builtinId 与样式配置。 */
export function stripBuiltinLayer(layer: MapLayer): MapLayer {
  if (!layer.builtinId) return layer
  return {
    ...layer,
    collection: { type: 'FeatureCollection', features: [] },
  }
}

export interface HydrateResult {
  layers: MapLayer[]
  /** 本次从内置数据回填要素的图层数 */
  hydrated: number
  /** 工程里引用了但当前版本不认识的内置数据集 id */
  missing: string[]
}

/** 打开工程/任务后调用：按 builtinId 把内置要素回填到内存图层。 */
export async function hydrateBuiltinLayers(input: MapLayer[]): Promise<HydrateResult> {
  const layers: MapLayer[] = []
  const missing: string[] = []
  let hydrated = 0
  for (const layer of input) {
    if (!layer.builtinId) {
      layers.push(layer)
      continue
    }
    const meta = findBuiltin(layer.builtinId)
    if (!meta) {
      missing.push(layer.builtinId)
      layers.push(layer)
      continue
    }
    if (layer.collection?.features?.length) {
      layers.push(layer)
      continue
    }
    const fc = await loadBuiltin(meta.id)
    if (!fc) {
      missing.push(layer.builtinId)
      layers.push(layer)
      continue
    }
    hydrated++
    layers.push({
      ...layer,
      collection: fc,
      kinds: layer.kinds?.length ? layer.kinds : ['Point'],
      bbox: layer.bbox ?? collectionBbox(fc),
      attribution: layer.attribution ?? meta.attribution,
      styles: layer.styles ?? {},
    })
  }
  return { layers, hydrated, missing }
}
