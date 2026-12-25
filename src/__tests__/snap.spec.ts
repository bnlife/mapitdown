import { describe, it, expect } from 'vitest'
import { makeRefPath, SnapIndex, type XY } from '@/lib/snap'

function horizontalIndex(): SnapIndex {
  // 三条顶点的水平线：顶点在 (0,0),(50,0),(100,0)
  const path = makeRefPath(0, [{ x: 0, y: 0 }, { x: 50, y: 0 }, { x: 100, y: 0 }], false)!
  return new SnapIndex([path])
}

function squareIndex(): SnapIndex {
  // 100×100 闭合方框，周长 400
  const path = makeRefPath(0, [
    { x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 100 }, { x: 0, y: 100 },
  ], true)!
  return new SnapIndex([path])
}

describe('makeRefPath', () => {
  it('rejects degenerate paths and drops duplicate closing vertex', () => {
    expect(makeRefPath(0, [{ x: 0, y: 0 }, { x: 0, y: 0.01 }], false)).toBeNull()
    const ring = makeRefPath(0, [
      { x: 0, y: 0 }, { x: 10, y: 0 }, { x: 10, y: 10 }, { x: 0, y: 0 },
    ], true)!
    expect(ring.pts).toHaveLength(3)
    expect(ring.total).toBeCloseTo(10 + 10 + Math.hypot(10, 10), 4)
    expect(ring.cum).toHaveLength(3)
  })
})

describe('SnapIndex.nearest', () => {
  it('finds nearest point on segment and reports arc-length s', () => {
    const idx = horizontalIndex()
    const hit = idx.nearest(30, 4, 6)!
    expect(hit).not.toBeNull()
    expect(hit.pathId).toBe(0)
    expect(hit.x).toBeCloseTo(30, 5)
    expect(hit.y).toBeCloseTo(0, 5)
    expect(hit.s).toBeCloseTo(30, 5)
    expect(hit.dist).toBeCloseTo(4, 5)
  })
  it('returns null beyond maxDist and clamps to segment ends', () => {
    const idx = horizontalIndex()
    expect(idx.nearest(30, 7, 6)).toBeNull()
    const end = idx.nearest(120, 2, 25)!
    expect(end.x).toBeCloseTo(100, 5)
    expect(end.s).toBeCloseTo(100, 5)
  })
})

describe('SnapIndex.subPath', () => {
  it('returns attach points and inner reference vertices for open lines', () => {
    const idx = horizontalIndex()
    const fwd = idx.subPath(0, 10, 80, 1)
    expect(fwd.map((p) => p.x)).toEqual([10, 50, 80])
    // 反向绘制（从右往左）仍按绘制方向输出
    const back = idx.subPath(0, 80, 10, -1)
    expect(back.map((p) => p.x)).toEqual([80, 50, 10])
    // 自动方向：开放线按起止先后
    const auto = idx.subPath(0, 80, 10, 0)
    expect(auto.map((p) => p.x)).toEqual([80, 50, 10])
  })

  it('wraps around closed rings and picks the shorter side on auto', () => {
    const idx = squareIndex()
    // 从 s=250（上边中点）到 s=50（下边中点）：正向经左侧，含顶点 300 与 0
    const fwd = idx.subPath(0, 250, 50, 1)
    expect(fwd.map((p) => [p.x, p.y])).toEqual([[50, 100], [0, 100], [0, 0], [50, 0]])
    // s=10 → s=90 严格在第一条边上，正向只有两端吸附点
    const short = idx.subPath(0, 10, 90, 0)
    expect(short.map((p) => [p.x, p.y])).toEqual([[10, 0], [90, 0]])
    // 反向（弧长递减）绕行长边：从 s=10 退到 s=90 需绕回并经过四个顶点
    const long = idx.subPath(0, 10, 90, -1)
    expect(long.map((p) => [p.x, p.y])).toEqual([
      [10, 0], [0, 0], [0, 100], [100, 100], [100, 0], [90, 0],
    ])
  })

  it('shortestDelta wraps on closed paths only', () => {
    const sq = squareIndex()
    expect(sq.shortestDelta(0, 390, 10)).toBeCloseTo(20, 5)
    expect(sq.shortestDelta(0, 10, 390)).toBeCloseTo(-20, 5)
    const line = horizontalIndex()
    expect(line.shortestDelta(0, 90, 10)).toBeCloseTo(-80, 5)
  })
})

describe('SnapIndex.pointAt', () => {
  it('interpolates along segments', () => {
    const idx = squareIndex()
    const p: XY = idx.pointAt(0, 150)
    expect(p.x).toBeCloseTo(100, 5)
    expect(p.y).toBeCloseTo(50, 5)
  })
})
