import { defineStore } from 'pinia'
import { projectBridge } from '@/bridge/project'
import { tilesBridge } from '@/bridge/tiles'
import { log } from '@/bridge/log'
import { moveKey, moveKeyTo, rasterKey, reconcileKeys, vectorKey } from '@/lib/stack'
import type { MapProject, OverlayLayer, StackKey, Viewport } from '@/types'

const PROJECT_SCHEMA = 'maploom.project/2'

interface State {
  project: MapProject | null
  path: string | null
  name: string
  dirty: boolean
  viewport: Viewport
  /** 统一图层栈：底图之上所有条目的顺序，头部 = 渲染最上。 */
  stack: StackKey[]
}

interface BuildPayload {
  layers: MapProject['layers']
  basemapId: string
  overlays: OverlayLayer[]
  stack: StackKey[]
}

export const useProjectStore = defineStore('project', {
  state: (): State => ({
    project: null,
    path: null,
    name: '未命名地图',
    dirty: false,
    viewport: { center: [105.0, 35.0], zoom: 3.0, bearing: 0, pitch: 0 },
    stack: [],
  }),

  actions: {
    async init() {
      try {
        this.viewport = await tilesBridge.getViewport()
      } catch (e) {
        await log('warn', `FE::projectStore | viewport load failed: ${e}`)
      }
    },

    setViewport(v: Viewport) {
      // 侧栏开合引起的 resize 也会发 moveend；只有视口真的变了才算文档改动
      const p = this.viewport
      const changed =
        p.center[0] !== v.center[0] || p.center[1] !== v.center[1] ||
        Math.abs(p.zoom - v.zoom) > 1e-6 ||
        (p.bearing ?? 0) !== (v.bearing ?? 0) || (p.pitch ?? 0) !== (v.pitch ?? 0)
      this.viewport = v
      if (changed) this.dirty = true
      // 视口持久化节流，不阻塞交互
      tilesBridge.saveViewport(v).catch(() => {})
    },

    setName(name: string) {
      this.name = name
      this.dirty = true
    },

    // ---- 统一图层栈 ----

    pushStack(key: StackKey) {
      if (!this.stack.includes(key)) this.stack.unshift(key)
    },

    dropStack(key: StackKey) {
      this.stack = this.stack.filter((k) => k !== key)
    },

    dropStackWhere(predicate: (k: StackKey) => boolean) {
      this.stack = this.stack.filter((k) => !predicate(k))
    },

    setStack(keys: StackKey[]) {
      this.stack = keys.slice()
    },

    /** 上移 delta=-1 / 下移 delta=1。 */
    moveStack(key: StackKey, delta: number) {
      const next = moveKey(this.stack, key, delta)
      if (next !== this.stack) {
        this.stack = next
        this.dirty = true
      }
    },

    /** 拖动排序：把 key 放到图层栈的最终索引（0 = 栈顶 / 渲染最上）。 */
    moveStackTo(key: StackKey, toIndex: number) {
      const next = moveKeyTo(this.stack, key, toIndex)
      if (next !== this.stack) {
        this.stack = next
        this.dirty = true
      }
    },

    /** 兜底：按当前实体清理失效键、补齐缺失键（打开工程或异常自愈时调用）。 */
    reconcileStack(layerIds: string[], overlayIds: string[]) {
      const valid = new Set<StackKey>([
        ...overlayIds.map(rasterKey),
        ...layerIds.map(vectorKey),
      ])
      const additions = [...overlayIds.map(rasterKey), ...layerIds.map(vectorKey)]
      const next = reconcileKeys(this.stack, valid, additions)
      if (next.join('|') !== this.stack.join('|')) this.stack = next
    },

    // ---- 工程文件 ----

    build(payload: BuildPayload): MapProject {
      return {
        schema: PROJECT_SCHEMA,
        name: this.name,
        viewport: this.viewport,
        basemap_id: payload.basemapId,
        overlays: payload.overlays,
        stack: payload.stack,
        layers: payload.layers,
      }
    },

    async save(path: string, project: MapProject) {
      await projectBridge.save(path, project)
      this.path = path
      this.project = project
      this.dirty = false
      await log('info', `FE::projectStore | saved ${path}`)
    },

    async open(path: string) {
      const p = await projectBridge.open(path)
      this.project = p
      this.path = path
      this.name = p.name ?? '未命名地图'
      this.viewport = p.viewport ?? this.viewport
      this.dirty = false
      return p
    },

    markDirty() {
      this.dirty = true
    },
  },
})
