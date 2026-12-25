import { describe, it, expect } from 'vitest'
import {
  dashArray, defaultStyleForKind, geoTypeOf, resolveAreaStyle, resolveLineStyle, resolvePointStyle,
} from '@/lib/style'
import { DEFAULT_STYLE, type LayerStyle } from '@/types'

describe('style resolution', () => {
  it('legacy layer styles fall back to color/opacity/width', () => {
    const legacy: LayerStyle = { ...DEFAULT_STYLE, color: '#123456', opacity: 0.4, width: 3 }
    expect(resolveLineStyle(legacy)).toMatchObject({ color: '#123456', opacity: 0.4, width: 3, dash: 'solid', casing: false, casingColor: '#ffffff' })
    expect(resolvePointStyle(legacy)).toEqual({ color: '#123456', opacity: 0.4, radius: 5 })
    expect(resolveAreaStyle(legacy)).toMatchObject({
      fillColor: '#123456', fillOpacity: 0.4,
      strokeColor: '#123456', strokeOpacity: 0.4, strokeWidth: 3,
      strokeDash: 'solid', strokeCasing: false,
    })
  })

  it('area styles split fill and stroke independently', () => {
    const s = defaultStyleForKind('Polygon', '#dc2626')
    const a = resolveAreaStyle(s)
    expect(a.fillColor).toBe('#dc2626')
    expect(a.fillOpacity).toBeCloseTo(0.22, 5)
    expect(a.strokeColor).toBe('#dc2626')
    expect(a.strokeOpacity).toBe(1)
    expect(a.strokeWidth).toBe(2)
  })

  it('new line / point defaults are ready to draw without covering the basemap', () => {
    const line = defaultStyleForKind('LineString', '#2563eb')
    expect(resolveLineStyle(line)).toMatchObject({ color: '#2563eb', width: 2, dash: 'solid', casing: false })
    const pt = defaultStyleForKind('Point', '#16a34a')
    expect(resolvePointStyle(pt)).toMatchObject({ color: '#16a34a', radius: 4 })
  })

  it('dash arrays only for dashed / dotted', () => {
    expect(dashArray('solid')).toBeUndefined()
    expect(dashArray('dashed')).toEqual([2.6, 1.8])
    expect(dashArray('dotted')).toEqual([0.1, 2])
  })

  it('normalises Multi* kinds for MapLibre geometry-type filters', () => {
    expect(geoTypeOf('MultiPolygon')).toBe('Polygon')
    expect(geoTypeOf('Polygon')).toBe('Polygon')
    expect(geoTypeOf('MultiLineString')).toBe('LineString')
    expect(geoTypeOf('MultiPoint')).toBe('Point')
  })
})
