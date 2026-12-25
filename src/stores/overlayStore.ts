import { defineStore } from 'pinia'
import { rasterKey } from '@/lib/stack'
import { useProjectStore } from './projectStore'
import type { OverlayLayer, TileSource } from '@/types'

let seq = 0
function nextId(): string {
  return `ovl-${Date.now()}-${seq++}`
}

interface State {
  /** 已叠加到当前地图的透明瓦片层，数组头部 = 渲染最上。 */
  overlays: OverlayLayer[]
  /** 递增标记：地图画布监听此值以增量同步 paint/layout。 */
  revision: number
}

export const useOverlayStore = defineStore('overlay', {
  state: (): State => ({
    overlays: [],
    revision: 0,
  }),

  getters: {
    visibleOverlays(state): OverlayLayer[] {
      return state.overlays.filter((o) => o.visible)
    },
    byId: (state) => (id: string): OverlayLayer | undefined =>
      state.overlays.find((o) => o.id === id),
    /** 图源目录项是否已勾选（叠加到地图上）。 */
    hasSource: (state) => (sourceId: string): boolean =>
      state.overlays.some((o) => o.source_id === sourceId),
    bySourceId: (state) => (sourceId: string): OverlayLayer | undefined =>
      state.overlays.find((o) => o.source_id === sourceId),
  },

  actions: {
    /** 从目录里的叠加层模板实例化一层，放进统一图层栈栈顶。同目录项只允许一层。 */
    addFromSource(s: TileSource): OverlayLayer | null {
      if (s.kind !== 'overlay') return null
      if (this.hasSource(s.id)) return this.bySourceId(s.id) ?? null
      const o: OverlayLayer = {
        id: nextId(),
        source_id: s.id,
        name: s.name,
        visible: true,
        opacity: s.opacity ?? 1,
      }
      this.overlays.unshift(o)
      const project = useProjectStore()
      project.pushStack(rasterKey(o.id))
      project.markDirty()
      this.revision++
      return o
    },

    /** 取消勾选：移除该目录项的全部实例，并清掉对应栈键。 */
    removeBySource(sourceId: string) {
      const gone = this.overlays.filter((o) => o.source_id === sourceId)
      if (!gone.length) return
      const project = useProjectStore()
      for (const o of gone) project.dropStack(rasterKey(o.id))
      this.overlays = this.overlays.filter((o) => o.source_id !== sourceId)
      project.markDirty()
      this.revision++
    },

    /** 勾选框切换：返回切换后是否处于勾选状态。幂等，不会叠出重复同名层。 */
    toggleSource(s: TileSource): boolean {
      if (s.kind !== 'overlay') return false
      if (this.hasSource(s.id)) {
        this.removeBySource(s.id)
        return false
      }
      return this.addFromSource(s) !== null
    },

    remove(id: string) {
      this.overlays = this.overlays.filter((o) => o.id !== id)
      const project = useProjectStore()
      project.dropStack(rasterKey(id))
      project.markDirty()
      this.revision++
    },

    toggle(id: string) {
      const o = this.overlays.find((x) => x.id === id)
      if (o) {
        o.visible = !o.visible
        useProjectStore().markDirty()
        this.revision++
      }
    },

    setOpacity(id: string, value: number) {
      const o = this.overlays.find((x) => x.id === id)
      if (o) {
        o.opacity = Math.min(1, Math.max(0, value))
        useProjectStore().markDirty()
        this.revision++
      }
    },

    /** 从工程文件恢复叠加层实例（栈顺序由调用方设置）。 */
    restore(list: OverlayLayer[]) {
      this.overlays = (list ?? []).map((o) => ({
        ...o,
        visible: o.visible ?? true,
        opacity: o.opacity ?? 1,
      }))
      this.revision++
    },

    clear() {
      const project = useProjectStore()
      project.dropStackWhere((k) => k.startsWith('r:'))
      this.overlays = []
      this.revision++
    },
  },
})
