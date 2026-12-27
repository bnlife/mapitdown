import { defineStore } from 'pinia'
import { importsBridge } from '@/bridge/imports'
import { log } from '@/bridge/log'
import { vectorKey } from '@/lib/stack'
import { useProjectStore } from './projectStore'
import { collectionBbox, loadBuiltin, type BuiltinDataset } from '@/lib/builtin'
import type { FeatureCollection, GeoFeature, GeometryKind, LayerStyle, MapLayer } from '@/types'
import { COLOR_PALETTE, DEFAULT_STYLE } from '@/types'
import { defaultStyleForKind } from '@/lib/style'

let seq = 0
function nextId(): string {
  return `layer-${Date.now()}-${seq++}`
}

/** 自动命名绘制图层：第一个叫「绘制图层」，之后「绘制图层 2 / 3 …」避开已有名称。 */
function nextDrawLayerName(layers: MapLayer[]): string {
  const base = '绘制图层'
  const names = new Set(layers.map((l) => l.name))
  if (!names.has(base)) return base
  let n = 2
  while (names.has(`${base} ${n}`)) n++
  return `${base} ${n}`
}

function defaultStyles(kinds: GeometryKind[], firstColor?: string): Record<string, LayerStyle> {
  const out: Record<string, LayerStyle> = {}
  kinds.forEach((k, i) => {
    const color = i === 0 && firstColor ? firstColor : COLOR_PALETTE[i % COLOR_PALETTE.length]
    out[k] = defaultStyleForKind(k, color)
  })
  return out
}

interface State {
  layers: MapLayer[]
  activeId: string
  importing: boolean
  /** 递增标记：地图画布监听此值以重建 source/layer */
  revision: number
  /** 最近一次绘制落下的几何类型，样式面板据此自动定位到对应分组 */
  lastAppendedKind: GeometryKind | ''
}

export const useLayerStore = defineStore('layer', {
  state: (): State => ({
    layers: [],
    activeId: '',
    importing: false,
    revision: 0,
    lastAppendedKind: '',
  }),

  getters: {
    active(state): MapLayer | undefined {
      return state.layers.find((l) => l.id === state.activeId)
    },
    visibleLayers(state): MapLayer[] {
      return state.layers.filter((l) => l.visible)
    },
    totalFeatures(state): number {
      return state.layers.reduce((n, l) => n + l.collection.features.length, 0)
    },
    /** 指定内置数据集是否已添加为图层。 */
    hasBuiltin: (state) => (builtinId: string): boolean =>
      state.layers.some((l) => l.builtinId === builtinId),
  },

  actions: {
    /** 批量导入：单个文件失败不影响其余，返回成功数与失败清单。 */
    async importFiles(paths: string[]) {
      this.importing = true
      const failures: string[] = []
      try {
        const results = await importsBridge.importFiles(paths)
        for (const r of results) {
          if (!r.ok || !r.collection) {
            failures.push(`${r.name}: ${r.error ?? '未知错误'}`)
            continue
          }
          this.addLayer({
            name: r.name,
            collection: r.collection,
            kinds: (r.geometry_kinds ?? []) as GeometryKind[],
            bbox: r.bbox,
            sourcePath: r.path,
          })
        }
        await log('info', `FE::layerStore | import ${results.length} files, ${failures.length} failed`)
        return { succeeded: results.length - failures.length, failures }
      } finally {
        this.importing = false
      }
    },

    /** 直接接收文本解析结果（粘贴 / 拖拽）。 */
    addFromText(name: string, collection: FeatureCollection) {
      const kinds = Array.from(
        new Set(collection.features.map((f) => f.geometry?.type).filter(Boolean)),
      ) as GeometryKind[]
      this.addLayer({ name, collection, kinds })
    },

    addLayer(input: Omit<MapLayer, 'id' | 'visible' | 'styles'> & { color?: string }) {
      const { color, ...data } = input
      const layer: MapLayer = {
        ...data,
        id: nextId(),
        visible: true,
        styles: defaultStyles(data.kinds, color),
      }
      this.layers.unshift(layer)
      this.activeId = layer.id
      // 新图层进入统一图层栈的栈顶
      useProjectStore().pushStack(vectorKey(layer.id))
      this.revision++
      return layer
    },

    /** 添加内置专题数据集为普通矢量图层；同一数据集只保留一层，重复添加时选中已有层。 */
    async addBuiltin(meta: BuiltinDataset): Promise<MapLayer | null> {
      const existing = this.layers.find((l) => l.builtinId === meta.id)
      if (existing) {
        this.activeId = existing.id
        return existing
      }
      const collection = await loadBuiltin(meta.id)
      if (!collection) return null
      const layer = this.addLayer({
        name: meta.name,
        collection,
        kinds: ['Point'],
        bbox: collectionBbox(collection),
        builtinId: meta.id,
        attribution: meta.attribution,
        color: meta.color,
      })
      // 专题参考层默认带名称标注（可在样式面板关闭）
      for (const k of layer.kinds) {
        if (layer.styles[k]) layer.styles[k] = { ...layer.styles[k], showLabels: true }
      }
      return layer
    },

    remove(id: string) {
      this.layers = this.layers.filter((l) => l.id !== id)
      if (this.activeId === id) this.activeId = this.layers[0]?.id ?? ''
      useProjectStore().dropStack(vectorKey(id))
      this.revision++
    },

    toggle(id: string) {
      const l = this.layers.find((x) => x.id === id)
      if (l) {
        l.visible = !l.visible
        this.revision++
        useProjectStore().markDirty()
      }
    },

    /** 仅在自身的数组内保留顺序；跨类型排序由 projectStore.stack 负责。 */
    move(id: string, delta: number) {
      const i = this.layers.findIndex((l) => l.id === id)
      const j = i + delta
      if (i < 0 || j < 0 || j >= this.layers.length) return
      const arr = this.layers.slice()
      ;[arr[i], arr[j]] = [arr[j], arr[i]]
      this.layers = arr
      this.revision++
    },

    setActive(id: string) {
      this.activeId = id
    },

    updateStyle(layerId: string, kind: string, partial: Partial<LayerStyle>) {
      const l = this.layers.find((x) => x.id === layerId)
      if (!l) return
      l.styles[kind] = { ...(l.styles[kind] ?? DEFAULT_STYLE), ...partial }
      this.revision++
    },

    /** 新建空白绘制图层：置于栈顶并设为活动图层，后续绘制落入其中。 */
    newDrawLayer(): MapLayer {
      const layer = this.addLayer({
        name: nextDrawLayerName(this.layers),
        collection: { type: 'FeatureCollection', features: [] },
        kinds: [],
      })
      useProjectStore().markDirty()
      return layer
    },

    rename(id: string, name: string) {
      const l = this.layers.find((x) => x.id === id)
      const next = name.trim()
      if (!l || !next || l.name === next) return
      l.name = next
      useProjectStore().markDirty()
    },

    /** 绘制工具产出的要素追加到活动图层（无图层或活动层为内置只读层时自动新建绘制图层）。 */
    appendFeature(feature: MapLayer['collection']['features'][number]) {
      let layer = this.active
      if (!layer || layer.builtinId) {
        layer = this.addLayer({
          name: nextDrawLayerName(this.layers),
          collection: { type: 'FeatureCollection', features: [] },
          kinds: [],
        })
      }
      layer.collection.features.push(feature)
      const kind = feature.geometry?.type as GeometryKind
      if (kind && !layer.kinds.includes(kind)) {
        const color = COLOR_PALETTE[layer.kinds.length % COLOR_PALETTE.length]
        layer.kinds.push(kind)
        layer.styles[kind] = defaultStyleForKind(kind, color)
      }
      this.lastAppendedKind = kind ?? ''
      this.revision++
      // 绘制落下的要素要触发工程自动保存
      useProjectStore().markDirty()
    },

    /** 按对象身份移除一个要素（手绘撤销用）；找不到返回 false。 */
    removeFeature(layerId: string, feature: GeoFeature): boolean {
      const l = this.layers.find((x) => x.id === layerId)
      if (!l) return false
      const i = l.collection.features.indexOf(feature)
      if (i < 0) return false
      l.collection.features.splice(i, 1)
      this.revision++
      useProjectStore().markDirty()
      return true
    },

    /** 按索引移除一个要素并返回它（橡皮擦用）；越界返回 null。 */
    removeFeatureAt(layerId: string, index: number): GeoFeature | null {
      const l = this.layers.find((x) => x.id === layerId)
      if (!l || index < 0 || index >= l.collection.features.length) return null
      const [removed] = l.collection.features.splice(index, 1)
      this.revision++
      useProjectStore().markDirty()
      return removed ?? null
    },

    /** 把擦除的要素插回原位置（Ctrl+Z 撤销擦除用）。 */
    insertFeatureAt(layerId: string, index: number, feature: GeoFeature): boolean {
      const l = this.layers.find((x) => x.id === layerId)
      if (!l) return false
      const i = Math.max(0, Math.min(index, l.collection.features.length))
      l.collection.features.splice(i, 0, feature)
      this.revision++
      useProjectStore().markDirty()
      return true
    },

    /** 清空某图层全部要素并返回被移除的数组（清空当前图层用，保留图层与样式）。 */
    clearFeatures(layerId: string): GeoFeature[] {
      const l = this.layers.find((x) => x.id === layerId)
      if (!l || !l.collection.features.length) return []
      const removed = l.collection.features.splice(0)
      this.revision++
      useProjectStore().markDirty()
      return removed
    },

    /** 把一批要素按原顺序放回图层最前面（Ctrl+Z 撤销清空用）。 */
    prependFeatures(layerId: string, features: GeoFeature[]): boolean {
      const l = this.layers.find((x) => x.id === layerId)
      if (!l || !features.length) return false
      l.collection.features = [...features, ...l.collection.features]
      this.revision++
      useProjectStore().markDirty()
      return true
    },

    /** 从工程文件恢复图层状态。栈顺序由调用方设置。 */
    restore(layers: MapLayer[]) {
      this.layers = layers.map((l) => ({ ...l, styles: l.styles ?? {} }))
      this.activeId = this.layers[0]?.id ?? ''
      this.lastAppendedKind = ''
      this.revision++
    },

    clear() {
      const project = useProjectStore()
      for (const l of this.layers) project.dropStack(vectorKey(l.id))
      this.layers = []
      this.activeId = ''
      this.lastAppendedKind = ''
      this.revision++
    },

    /** 合并所有可见图层为一个 FeatureCollection，供导出使用。 */
    mergedCollection(): FeatureCollection {
      return {
        type: 'FeatureCollection',
        features: this.visibleLayers.flatMap((l) => l.collection.features),
      }
    },
  },
})
