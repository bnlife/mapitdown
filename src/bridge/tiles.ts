import { invoke } from '@tauri-apps/api/core'
import type { TileSource, Viewport, CacheStats } from '@/types'

export const tilesBridge = {
  listSources: () => invoke<TileSource[]>('list_sources'),
  getActiveSource: () => invoke<TileSource>('get_active_source'),
  addSource: (source: TileSource) => invoke<TileSource[]>('add_source', { source }),
  removeSource: (id: string) => invoke<TileSource[]>('remove_source', { id }),
  setActiveSource: (id: string) => invoke<TileSource>('set_active_source', { id }),
  getViewport: () => invoke<Viewport>('get_viewport'),
  saveViewport: (viewport: Viewport) => invoke<void>('save_viewport', { viewport }),
  /** sourceId 指明用哪个图源模板；底图与每个叠加层各自调用。 */
  getTile: (sourceId: string, z: number, x: number, y: number) =>
    invoke<number[]>('get_tile', { sourceId, z, x, y }),
  getCacheStats: () => invoke<CacheStats>('get_cache_stats'),
  clearTileCache: () => invoke<void>('clear_tile_cache'),
}
