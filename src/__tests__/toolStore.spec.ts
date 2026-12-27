import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useToolStore } from '@/stores/toolStore'

describe('toolStore right-click eraser toggle', () => {
  beforeEach(() => setActivePinia(createPinia()))

  it('goes draw mode -> eraser -> back to the same draw mode', () => {
    const t = useToolStore()
    for (const mode of ['freehand', 'point', 'line', 'polygon'] as const) {
      t.setMode(mode)
      t.toggleEraseFromDraw()
      expect(t.mode).toBe('erase')
      expect(t.eraseReturn).toBe(mode)
      t.toggleEraseFromDraw()
      expect(t.mode).toBe(mode)
      expect(t.eraseReturn).toBe('')
    }
  })

  it('returns to pan when eraser was entered from the toolbar or E key', () => {
    const t = useToolStore()
    t.setMode('erase')
    expect(t.eraseReturn).toBe('')
    t.toggleEraseFromDraw()
    expect(t.mode).toBe('pan')
  })

  it('ignores pan and measure modes', () => {
    const t = useToolStore()
    for (const mode of ['pan', 'measure-line', 'measure-polygon'] as const) {
      t.setMode(mode)
      t.toggleEraseFromDraw()
      expect(t.mode).toBe(mode)
    }
  })

  it('clears stale return mode when switching tools explicitly', () => {
    const t = useToolStore()
    t.setMode('line')
    t.toggleEraseFromDraw()
    t.setMode('erase')
    expect(t.eraseReturn).toBe('')
    t.toggleEraseFromDraw()
    expect(t.mode).toBe('pan')
  })
})
