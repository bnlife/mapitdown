import { describe, it, expect, beforeEach } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useOverlayStore } from '@/stores/overlayStore'
import { useProjectStore } from '@/stores/projectStore'
import type { TileSource } from '@/types'

function overlaySource(id: string): TileSource {
  return {
    id,
    name: `叠加层 ${id}`,
    template: `https://example.com/${id}/{z}/{x}/{y}.png`,
    attribution: '',
    tile_size: 256,
    min_zoom: 0,
    max_zoom: 19,
    kind: 'overlay',
    category: '参考',
    opacity: 1,
    builtin: true,
  }
}

describe('图源勾选：叠加层实例与图层栈一致', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('勾选后生成唯一一层，并进入统一图层栈', () => {
    const overlays = useOverlayStore()
    const project = useProjectStore()
    const s = overlaySource('boundaries')

    expect(overlays.hasSource(s.id)).toBe(false)
    overlays.addFromSource(s)
    expect(overlays.overlays).toHaveLength(1)
    expect(overlays.hasSource(s.id)).toBe(true)
    expect(project.stack).toEqual([`r:${overlays.overlays[0].id}`])
  })

  it('重复勾选不会叠出同名同款多层', () => {
    const overlays = useOverlayStore()
    const s = overlaySource('transportation')
    overlays.addFromSource(s)
    overlays.addFromSource(s)
    overlays.toggleSource(s) // 已勾选 → 变为取消
    overlays.toggleSource(s) // 再勾选
    expect(overlays.overlays).toHaveLength(1)
    expect(overlays.overlays[0].source_id).toBe('transportation')
  })

  it('取消勾选同时移除实例与栈键', () => {
    const overlays = useOverlayStore()
    const project = useProjectStore()
    const s = overlaySource('ocean-ref')
    overlays.addFromSource(s)
    expect(project.stack.some((k) => k.startsWith('r:'))).toBe(true)

    overlays.removeBySource(s.id)
    expect(overlays.overlays).toHaveLength(0)
    expect(overlays.hasSource(s.id)).toBe(false)
    expect(project.stack.some((k) => k.startsWith('r:'))).toBe(false)
  })

  it('多个叠加层可同时勾选，各自独立', () => {
    const overlays = useOverlayStore()
    overlays.addFromSource(overlaySource('a'))
    overlays.addFromSource(overlaySource('b'))
    expect(overlays.overlays).toHaveLength(2)
    overlays.toggleSource(overlaySource('a'))
    expect(overlays.overlays.map((o) => o.source_id)).toEqual(['b'])
  })

  it('底图不能当作叠加层勾选', () => {
    const overlays = useOverlayStore()
    const basemap = { ...overlaySource('default'), kind: 'basemap' as const }
    expect(overlays.toggleSource(basemap)).toBe(false)
    expect(overlays.overlays).toHaveLength(0)
  })
})
