import { describe, it, expect } from 'vitest'
import {
  simplifyRDP, smoothRun, resolveClosure, isSimplePolygon, polygonArea, stitchStroke,
  polylineLength, type XY, type StrokeSample,
} from '@/lib/handdraw'

function circle(cx: number, cy: number, r: number, n: number, gap = 0): XY[] {
  const pts: XY[] = []
  for (let i = 0; i < n - gap; i++) {
    const a = (Math.PI * 2 * i) / n
    pts.push({ x: cx + Math.cos(a) * r, y: cy + Math.sin(a) * r })
  }
  return pts
}

describe('simplifyRDP / smoothRun', () => {
  it('keeps endpoints and drops near-collinear points', () => {
    const pts: XY[] = [
      { x: 0, y: 0 }, { x: 10, y: 0.2 }, { x: 20, y: -0.1 }, { x: 30, y: 0.05 }, { x: 40, y: 0 },
    ]
    const out = simplifyRDP(pts, 1)
    expect(out).toEqual([{ x: 0, y: 0 }, { x: 40, y: 0 }])
  })
  it('keeps a real corner', () => {
    const out = simplifyRDP([{ x: 0, y: 0 }, { x: 0, y: 20 }, { x: 20, y: 20 }], 1)
    expect(out).toHaveLength(3)
  })
  it('smooth keeps endpoints and averages interior points', () => {
    const out = smoothRun([{ x: 0, y: 0 }, { x: 10, y: 8 }, { x: 20, y: 0 }], 1)
    expect(out[0]).toEqual({ x: 0, y: 0 })
    expect(out[2]).toEqual({ x: 20, y: 0 })
    expect(out[1]).toEqual({ x: 10, y: 4 })
  })
})

describe('isSimplePolygon', () => {
  it('detects bow-tie self intersection', () => {
    const bow: XY[] = [{ x: 0, y: 0 }, { x: 10, y: 10 }, { x: 10, y: 0 }, { x: 0, y: 10 }]
    expect(isSimplePolygon(bow)).toBe(false)
    expect(polygonArea(bow)).toBeCloseTo(0, 6)
    const square: XY[] = [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }, { x: 0, y: 10 }]
    expect(isSimplePolygon(square)).toBe(true)
    expect(polygonArea(square)).toBeCloseTo(100, 4)
  })
})

describe('resolveClosure', () => {
  it('discards tiny strokes', () => {
    expect(resolveClosure([{ x: 0, y: 0 }, { x: 3, y: 1 }]).kind).toBe('discard')
    expect(resolveClosure([{ x: 0, y: 0 }]).kind).toBe('discard')
  })

  it('keeps an open polyline when it does not close', () => {
    const pts = [{ x: 0, y: 0 }, { x: 30, y: 2 }, { x: 60, y: 5 }, { x: 90, y: 10 }]
    const res = resolveClosure(pts)
    expect(res.kind).toBe('open')
    if (res.kind === 'open') expect(res.pts[res.pts.length - 1].x).toBeCloseTo(90, 5)
  })

  it('snaps the end point to the start when within 12px', () => {
    // 画一个近似圆，最后一点离起点 5px
    const pts = circle(100, 100, 60, 24)
    pts.push({ x: 158, y: 96 })
    const res = resolveClosure(pts)
    expect(res.kind).toBe('snap')
    if (res.kind === 'snap') {
      expect(res.loop.length).toBeGreaterThan(10)
      expect(isSimplePolygon(res.loop)).toBe(true)
    }
  })

  it('does not snap when end is too far from start', () => {
    const pts = circle(100, 100, 60, 24, 4)
    expect(resolveClosure(pts).kind).toBe('open')
  })

  it('closes at head/tail crossing and trims both overhanging ends', () => {
    // 起笔在左侧向上，绕一个矩形，收笔斜穿回左侧（与起笔段相交）
    const pts: XY[] = [
      { x: 0, y: 100 }, { x: 0, y: 0 }, { x: 100, y: 0 },
      { x: 100, y: 100 }, { x: 40, y: 100 }, { x: -30, y: 50 },
    ]
    const res = resolveClosure(pts)
    expect(res.kind).toBe('loop')
    if (res.kind === 'loop') {
      const head = res.loop[0]
      expect(head.x).toBeCloseTo(0, 5)
      expect(head.y).toBeCloseTo(71.4286, 3)
      // 前缀 28.57px、笔尾约 36.9px 被裁掉
      expect(res.trimmedHead).toBeCloseTo(28.571, 2)
      expect(res.trimmedTail).toBeCloseTo(36.87, 1)
      // 回路 = 交点 + 原矩形四个角（P1..P4，共 5 点）
      expect(res.loop).toHaveLength(5)
      expect(polygonArea(res.loop)).toBeGreaterThan(4000)
      expect(isSimplePolygon(res.loop)).toBe(true)
    }
  })

  it('refuses a loop candidate whose interior crosses itself', () => {
    // 8 字形：两个环交叉，裁剪出来的最大回路仍不简单 → 最终不闭合成面
    const pts: XY[] = [
      { x: 0, y: 0 }, { x: 80, y: 80 }, { x: 80, y: 0 }, { x: 0, y: 80 }, { x: 120, y: 80 },
    ]
    const res = resolveClosure(pts)
    expect(res.kind).toBe('open')
  })
})

describe('stitchStroke', () => {
  it('smooths and simplifies a freehand stroke', () => {
    const samples: StrokeSample[] = []
    for (let i = 0; i <= 50; i++) samples.push({ x: i * 2, y: Math.sin(i) * 0.4 })
    const pts = stitchStroke(samples)
    expect(pts.length).toBeLessThan(12)
    expect(polylineLength(pts)).toBeCloseTo(100, 0)
    expect(pts[0]).toEqual({ x: 0, y: 0 })
  })

  it('keeps endpoints and deduplicates repeated samples', () => {
    const pts = stitchStroke([
      { x: 0, y: 0 }, { x: 0, y: 0 }, { x: 10, y: 0 }, { x: 20, y: 0 }, { x: 20, y: 0 },
    ])
    expect(pts[0]).toEqual({ x: 0, y: 0 })
    expect(pts[pts.length - 1]).toEqual({ x: 20, y: 0 })
    expect(pts).toHaveLength(2)
  })

  it('handles empty and single-sample strokes', () => {
    expect(stitchStroke([])).toEqual([])
    expect(stitchStroke([{ x: 3, y: 4 }])).toEqual([{ x: 3, y: 4 }])
  })
})
