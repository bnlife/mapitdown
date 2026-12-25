import { describe, expect, it } from 'vitest'
import {
  computeMeasure,
  haversineMeters,
  polygonAreaSqm,
  polygonCentroid,
  ringPerimeterMeters,
  type LngLat,
} from '@/lib/measure'

const R = 6_371_008.8

describe('measure geometry', () => {
  it('haversine 赤道上一度约 111.2 km', () => {
    const d = haversineMeters([0, 0], [1, 0])
    expect(Math.abs(d - 111_195)).toBeLessThan(100)
  })

  it('球面面积：赤道到 90° 的四分之一球 ≈ πR²/2', () => {
    const ring: LngLat[] = [[0, 0], [90, 0], [90, 90], [0, 90]]
    const expected = (Math.PI * R * R) / 2
    const got = polygonAreaSqm(ring)
    expect(Math.abs(got - expected) / expected).toBeLessThan(0.02)
  })

  it('跨日界线的面积按短边计算', () => {
    const ring: LngLat[] = [[179, 0], [-179, 0], [-179, 1], [179, 1]]
    const got = polygonAreaSqm(ring)
    const expected = haversineMeters([179, 0], [-179, 0]) * haversineMeters([179, 0], [179, 1])
    expect(Math.abs(got - expected) / expected).toBeLessThan(0.01)
  })

  it('周长自动闭合', () => {
    const ring: LngLat[] = [[0, 0], [1, 0], [1, 1], [0, 1]]
    const p = ringPerimeterMeters(ring)
    expect(p).toBeGreaterThan(4 * 111_000)
    expect(p).toBeLessThan(4 * 112_000)
  })

  it('质心取多边形中心', () => {
    const c = polygonCentroid([[0, 0], [2, 0], [2, 2], [0, 2]])
    expect(c).not.toBeNull()
    expect(c![0]).toBeCloseTo(1, 6)
    expect(c![1]).toBeCloseTo(1, 6)
  })

  it('测距：单个点 + 光标即可预览本段与总长，够 2 点才能完成', () => {
    const live = computeMeasure('line', [[0, 0]], [1, 0], false)
    expect(live.liveSegment).toBeGreaterThan(111_000)
    expect(live.total).toBeCloseTo(live.liveSegment!, 6)
    expect(live.canFinish).toBe(false)

    const done = computeMeasure('line', [[0, 0], [1, 0], [1, 1]], [50, 50], true)
    expect(done.liveSegment).toBeNull()
    expect(done.segments).toHaveLength(2)
    expect(done.total).toBeCloseTo(done.segments[0] + done.segments[1], 6)
    expect(done.canFinish).toBe(true)
  })

  it('测距：未完成时总长叠加实时段', () => {
    const m = computeMeasure('line', [[0, 0], [1, 0]], [1, 1], false)
    const confirmed = haversineMeters([0, 0], [1, 0])
    const live = haversineMeters([1, 0], [1, 1])
    expect(m.liveSegment).toBeCloseTo(live, 6)
    expect(m.total).toBeCloseTo(confirmed + live, 6)
  })

  it('测面积：完成后追加闭合边，给出面积/周长/质心', () => {
    const pts: LngLat[] = [[0, 0], [1, 0], [1, 1], [0, 1]]
    const m = computeMeasure('area', pts, [80, 80], true)
    expect(m.area).not.toBeNull()
    expect(m.area!).toBeGreaterThan(1.2e10)
    expect(m.area!).toBeLessThan(1.3e10)
    expect(m.segments).toHaveLength(4)
    expect(m.perimeter).toBeCloseTo(ringPerimeterMeters(pts), 6)
    expect(m.centroid![0]).toBeCloseTo(0.5, 6)
    expect(m.centroid![1]).toBeCloseTo(0.5, 6)
    expect(m.canFinish).toBe(true)
  })

  it('测面积：未完成时用光标预览三角形并实时算面积', () => {
    const m = computeMeasure('area', [[0, 0], [1, 0]], [1, 1], false)
    expect(m.ring).toEqual([[0, 0], [1, 0], [1, 1]])
    expect(m.area).not.toBeNull()
    expect(m.area!).toBeGreaterThan(0)
    expect(m.canFinish).toBe(false)
    expect(computeMeasure('area', [[0, 0], [1, 0], [1, 1]], [1, 1], false).canFinish).toBe(true)
  })
})
