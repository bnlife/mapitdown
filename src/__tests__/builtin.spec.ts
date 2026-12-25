import { describe, it, expect, beforeEach } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import {
  BUILTIN_DATASETS, collectionBbox, findBuiltin, hydrateBuiltinLayers, loadBuiltin, stripBuiltinLayer,
} from '@/lib/builtin'
import { useLayerStore } from '@/stores/layerStore'
import { useProjectStore } from '@/stores/projectStore'
import type { MapLayer } from '@/types'

function makeBuiltinLayer(overrides: Partial<MapLayer> = {}): MapLayer {
  return {
    id: 'layer-builtin',
    name: '全国重点文物保护单位',
    visible: true,
    collection: { type: 'FeatureCollection', features: [] },
    kinds: ['Point'],
    bbox: [73, 3, 136, 54],
    styles: {
      Point: { color: '#c2410c', opacity: 0.9, width: 2, showLabels: false },
    },
    builtinId: 'heritage-cn-national',
    attribution: '© OpenStreetMap contributors · ODbL 1.0',
    ...overrides,
  }
}

describe('内置专题数据层', () => {
  it('每个内置数据集的元数据与打包数据一致', async () => {
    expect(new Set(BUILTIN_DATASETS.map((d) => d.id)).size).toBe(BUILTIN_DATASETS.length)
    for (const meta of BUILTIN_DATASETS) {
      expect(findBuiltin(meta.id)).toBe(meta)
      const fc = await loadBuiltin(meta.id)
      expect(fc).not.toBeNull()
      expect(fc!.type).toBe('FeatureCollection')
      expect(fc!.features.length).toBe(meta.featureCount)
      for (const f of fc!.features) {
        expect(f.geometry.type).toBe('Point')
        const [lon, lat] = f.geometry.coordinates as [number, number]
        expect(lon).toBeGreaterThanOrEqual(73)
        expect(lon).toBeLessThanOrEqual(136.5)
        expect(lat).toBeGreaterThanOrEqual(3)
        expect(lat).toBeLessThanOrEqual(54.5)
        expect(typeof f.properties.name).toBe('string')
        expect(String(f.properties.name).length).toBeGreaterThan(0)
        expect(f.properties.source).toBe('OpenStreetMap')
      }
      const box = collectionBbox(fc!)
      expect(box).toBeDefined()
      expect(box![0]).toBeLessThan(box![2])
      expect(box![1]).toBeLessThan(box![3])
    }
  })

  it('文物点数据包含批次、类别与编号等属性', async () => {
    const fc = await loadBuiltin('heritage-cn-national')
    const byName = new Map(fc!.features.map((f) => [f.properties.name as string, f]))
    const suspend = byName.get('悬空寺')
    expect(suspend).toBeDefined()
    expect(suspend!.properties.ref).toBe('2-0030-3-015')
    expect(suspend!.properties.category).toBe('古建筑')
    expect(suspend!.properties.batch).toBe('第二批')
    expect(suspend!.properties.year).toBe(1982)
    // 旧分类归一到现行类别
    const cats = new Set(fc!.features.map((f) => f.properties.category).filter(Boolean))
    expect(cats.has('古建筑及历史纪念建筑物')).toBe(false)
    expect(cats.has('石窟寺')).toBe(false)
  })

  it('保存工程时内置层只保留引用、样式与范围，不写入要素', async () => {
    const fc = await loadBuiltin('heritage-cn-national')
    const layer = makeBuiltinLayer({ collection: fc! })
    const stripped = stripBuiltinLayer(layer)
    expect(stripped.collection.features).toHaveLength(0)
    expect(stripped.builtinId).toBe('heritage-cn-national')
    expect(stripped.kinds).toEqual(['Point'])
    expect(stripped.bbox).toEqual(layer.bbox)
    expect(stripped.styles).toEqual(layer.styles)
    expect(stripped.attribution).toBe(layer.attribution)
    // 不修改内存里的原图层（其要素仍用于渲染）
    expect(layer.collection.features).toHaveLength(fc!.features.length)
  })

  it('普通导入图层不被 strip 改动', () => {
    const layer: MapLayer = {
      id: 'layer-import',
      name: 'my.geojson',
      visible: true,
      collection: {
        type: 'FeatureCollection',
        features: [{
          type: 'Feature',
          geometry: { type: 'Point', coordinates: [116.4, 39.9] },
          properties: { name: '测试点' },
        }],
      },
      kinds: ['Point'],
      styles: {},
    }
    expect(stripBuiltinLayer(layer)).toBe(layer)
  })

  it('打开工程时按 builtinId 回填数据，并报告未知数据集', async () => {
    const stripped = stripBuiltinLayer(makeBuiltinLayer())
    const unknown = makeBuiltinLayer({ id: 'layer-unknown', builtinId: 'not-exist' })
    const normal: MapLayer = {
      id: 'layer-normal', name: '手绘', visible: true,
      collection: { type: 'FeatureCollection', features: [] }, kinds: [], styles: {},
    }

    const res = await hydrateBuiltinLayers([stripped, normal, unknown])
    expect(res.hydrated).toBe(1)
    expect(res.missing).toEqual(['not-exist'])
    expect(res.layers).toHaveLength(3)

    const restored = res.layers[0]
    expect(restored.builtinId).toBe('heritage-cn-national')
    expect(restored.collection.features.length).toBe(findBuiltin('heritage-cn-national')!.featureCount)
    expect(restored.kinds).toEqual(['Point'])
    expect(restored.styles.Point.color).toBe('#c2410c')
    expect(restored.attribution).toBe('© OpenStreetMap contributors · ODbL 1.0')
    expect(res.layers[1]).toBe(normal)
    expect(res.layers[2].collection.features).toHaveLength(0)
  })

  it('内存中已带要素的内置层不会重复加载', async () => {
    const fc = await loadBuiltin('heritage-cn-national')
    const layer = makeBuiltinLayer({ collection: fc! })
    const res = await hydrateBuiltinLayers([layer])
    expect(res.hydrated).toBe(0)
    expect(res.layers[0]).toBe(layer)
  })
})

describe('内置专题层加入图层栈', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('添加后成为普通矢量图层并进入统一图层栈，重复添加不叠加', async () => {
    const layers = useLayerStore()
    const project = useProjectStore()
    const meta = BUILTIN_DATASETS[0]

    const first = await layers.addBuiltin(meta)
    expect(first).not.toBeNull()
    expect(first!.builtinId).toBe(meta.id)
    expect(first!.collection.features).toHaveLength(meta.featureCount)
    expect(first!.attribution).toBe(meta.attribution)
    expect(first!.styles.Point.color).toBe(meta.color)
    // 专题参考层默认开启名称标注
    expect(first!.styles.Point.showLabels).toBe(true)
    expect(first!.bbox).toBeDefined()
    expect(project.stack).toEqual([`v:${first!.id}`])
    expect(layers.hasBuiltin(meta.id)).toBe(true)

    const again = await layers.addBuiltin(meta)
    expect(again!.id).toBe(first!.id)
    expect(layers.layers).toHaveLength(1)
    expect(project.stack).toHaveLength(1)
  })

  it('内置层激活时绘制要素会新建「绘制图层」，不把要素写进内置层', async () => {
    const layers = useLayerStore()
    const meta = BUILTIN_DATASETS[0]
    const builtin = (await layers.addBuiltin(meta))!
    const before = builtin.collection.features.length

    layers.appendFeature({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: [116.4, 39.9] },
      properties: { name: '点 1' },
    })

    expect(layers.layers).toHaveLength(2)
    const drawn = layers.layers.find((l) => l.name === '绘制图层')
    expect(drawn).toBeDefined()
    expect(drawn!.builtinId).toBeUndefined()
    expect(drawn!.collection.features).toHaveLength(1)
    expect(layers.activeId).toBe(drawn!.id)
    // 内置层仍是完整的内置数据
    expect(builtin.collection.features).toHaveLength(before)
    expect(layers.layers.find((l) => l.id === builtin.id)!.collection.features).toHaveLength(before)
  })
})
