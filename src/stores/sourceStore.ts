import { defineStore } from 'pinia'
import { tilesBridge } from '@/bridge/tiles'
import { log } from '@/bridge/log'
import type { TileSource, CacheStats } from '@/types'

interface State {
  /** 图源目录：底图 + 叠加层模板。 */
  sources: TileSource[]
  /** 当前底图 id（唯一、互斥）。 */
  activeId: string
  stats: CacheStats
  loading: boolean
}

const CATEGORY_ORDER = ['地形', '影像', '街道', '专题', '参考', '其他']

export const useSourceStore = defineStore('source', {
  state: (): State => ({
    sources: [],
    activeId: '',
    stats: { bytes: 0, files: 0 },
    loading: false,
  }),

  getters: {
    active(state): TileSource | undefined {
      return state.sources.find((s) => s.id === state.activeId && s.kind === 'basemap')
    },
    basemaps(state): TileSource[] {
      return state.sources.filter((s) => s.kind === 'basemap')
    },
    overlayCatalog(state): TileSource[] {
      return state.sources.filter((s) => s.kind === 'overlay')
    },
    byId: (state) => (id: string): TileSource | undefined =>
      state.sources.find((s) => s.id === id),
    /** 底图按用途分组，供单选列表展示。 */
    basemapGroups(state): { category: string; items: TileSource[] }[] {
      const map = new Map<string, TileSource[]>()
      for (const s of state.sources) {
        if (s.kind !== 'basemap') continue
        const c = s.category || '其他'
        if (!map.has(c)) map.set(c, [])
        map.get(c)!.push(s)
      }
      const rank = (c: string) => {
        const i = CATEGORY_ORDER.indexOf(c)
        return i < 0 ? 99 : i
      }
      return [...map.keys()]
        .sort((a, b) => rank(a) - rank(b))
        .map((category) => ({ category, items: map.get(category)! }))
    },
  },

  actions: {
    async load() {
      this.loading = true
      try {
        const [sources, active] = await Promise.all([
          tilesBridge.listSources(),
          tilesBridge.getActiveSource(),
        ])
        this.sources = sources
        this.activeId = active.id
        await this.refreshStats()
      } catch (e) {
        await log('error', `FE::sourceStore | load failed: ${e}`)
      } finally {
        this.loading = false
      }
    },

    async refreshStats() {
      try {
        this.stats = await tilesBridge.getCacheStats()
      } catch (e) {
        await log('warn', `FE::sourceStore | stats failed: ${e}`)
      }
    },

    async setActive(id: string) {
      const prev = this.activeId
      try {
        await tilesBridge.setActiveSource(id)
        this.activeId = id
        await this.refreshStats()
        await log('info', `FE::sourceStore | basemap ${prev} → ${id}`)
      } catch (e) {
        await log('error', `FE::sourceStore | switch failed: ${e}`)
        throw e
      }
    },

    async add(source: TileSource) {
      this.sources = await tilesBridge.addSource(source)
    },

    async remove(id: string) {
      this.sources = await tilesBridge.removeSource(id)
      if (!this.sources.find((s) => s.id === this.activeId && s.kind === 'basemap')) {
        this.activeId = this.sources.find((s) => s.kind === 'basemap')?.id ?? ''
      }
    },

    async clearCache() {
      await tilesBridge.clearTileCache()
      await this.refreshStats()
    },
  },
})
