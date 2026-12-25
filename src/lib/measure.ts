/**
 * 测距 / 测面积的前端几何计算与实时预览状态。
 * 距离与面积公式必须和 src-tauri/src/geom.rs 保持一致：
 * - 距离：Haversine，地球平均半径 6_371_008.8 m
 * - 面积：球面经度带积分（Chamberlain-Duquette），经度差归一到 [-180, 180]
 * 这样画布上的实时预览、完成后的总长/面积与后端量测结果一致。
 */

export type LngLat = [number, number]
export type MeasureKind = 'line' | 'area'

const EARTH_RADIUS = 6_371_008.8
const D2R = Math.PI / 180

export interface MeasureInfo {
  kind: MeasureKind
  finished: boolean
  /** 已点击的节点（线：折线顶点；面：多边形顶点，不重复首点） */
  points: LngLat[]
  /** 已确认的分段长度（米）：线为相邻点；面为相邻边，完成后追加闭合边 */
  segments: number[]
  /** 实时橡皮筋段（末点→光标，米）；已完成为 null，距离过小时也视为 null */
  liveSegment: number | null
  /** 线：含实时段的总长（米）；面为 null */
  total: number | null
  /** 面：含光标预览的面积（平方米）；线为 null */
  area: number | null
  /** 面：周长（米，含闭合边 / 光标预览）；线为 null */
  perimeter: number | null
  /** 面完成后多边形质心（面积标签锚点） */
  centroid: LngLat | null
  /** 面：预览 / 最终多边形环（线为 null） */
  ring: LngLat[] | null
  canFinish: boolean
}

export function haversineMeters(a: LngLat, b: LngLat): number {
  const [lng1, lat1] = [a[0] * D2R, a[1] * D2R]
  const [lng2, lat2] = [b[0] * D2R, b[1] * D2R]
  const dLat = lat2 - lat1
  const dLng = lng2 - lng1
  const h = Math.sin(dLat / 2) ** 2 + Math.cos(lat1) * Math.cos(lat2) * Math.sin(dLng / 2) ** 2
  return 2 * EARTH_RADIUS * Math.asin(Math.sqrt(h))
}

function normalizeLngDelta(d: number): number {
  let v = d % 360
  if (v > 180) v -= 360
  else if (v < -180) v += 360
  return v
}

/** 球面多边形面积（平方米）；ring 可开环，首尾自动闭合。 */
export function polygonAreaSqm(ring: readonly LngLat[]): number {
  if (ring.length < 3) return 0
  let sum = 0
  for (let i = 0; i < ring.length; i++) {
    const p = ring[i]
    const q = ring[(i + 1) % ring.length]
    const dLng = normalizeLngDelta(q[0] - p[0]) * D2R
    sum += dLng * (2 + Math.sin(p[1] * D2R) + Math.sin(q[1] * D2R))
  }
  return Math.abs((EARTH_RADIUS * EARTH_RADIUS * sum) / 2)
}

/** 闭合环周长（米），首尾自动闭合。 */
export function ringPerimeterMeters(ring: readonly LngLat[]): number {
  if (ring.length < 2) return 0
  let sum = 0
  for (let i = 0; i < ring.length; i++) {
    sum += haversineMeters(ring[i], ring[(i + 1) % ring.length])
  }
  return sum
}

/** 多边形质心（平面面积加权，经纬度平面足够作为标签锚点）。 */
export function polygonCentroid(points: readonly LngLat[]): LngLat | null {
  if (points.length < 3) return null
  let twiceArea = 0
  let cx = 0
  let cy = 0
  for (let i = 0; i < points.length; i++) {
    const [x1, y1] = points[i]
    const [x2, y2] = points[(i + 1) % points.length]
    const f = x1 * y2 - x2 * y1
    twiceArea += f
    cx += (x1 + x2) * f
    cy += (y1 + y2) * f
  }
  if (Math.abs(twiceArea) < 1e-12) {
    // 退化（共线 / 跨日界线）时退回顶点平均，避免标签跑飞
    const n = points.length
    return [
      points.reduce((s, p) => s + p[0], 0) / n,
      points.reduce((s, p) => s + p[1], 0) / n,
    ]
  }
  return [cx / (3 * twiceArea), cy / (3 * twiceArea)]
}

/**
 * 由当前点集、光标与是否完成，算出一次量测所需的全部展示信息。
 * 光标为 null（已离开地图或正在拖动节点）时不生成实时预览。
 */
export function computeMeasure(
  kind: MeasureKind,
  points: readonly LngLat[],
  cursor: LngLat | null,
  finished: boolean,
): MeasureInfo {
  const pts = points as LngLat[]
  const segments: number[] = []
  for (let i = 0; i + 1 < pts.length; i++) segments.push(haversineMeters(pts[i], pts[i + 1]))

  const last = pts.length ? pts[pts.length - 1] : null
  let liveSegment: number | null = null
  if (!finished && cursor && last) {
    const d = haversineMeters(last, cursor)
    if (d > 0.5) liveSegment = d
  }

  if (kind === 'line') {
    const confirmed = segments.reduce((a, b) => a + b, 0)
    const total = confirmed > 0 || liveSegment != null ? confirmed + (liveSegment ?? 0) : null
    return {
      kind,
      finished,
      points: pts,
      segments,
      liveSegment,
      total,
      area: null,
      perimeter: null,
      centroid: null,
      ring: null,
      canFinish: pts.length >= 2,
    }
  }

  let ring: LngLat[] | null = null
  if (finished) {
    if (pts.length >= 3) {
      ring = pts.slice()
      segments.push(haversineMeters(pts[pts.length - 1], pts[0]))
    }
  } else if (pts.length >= 3) {
    ring = cursor ? [...pts, cursor] : pts.slice()
  } else if (pts.length === 2 && cursor) {
    ring = [...pts, cursor]
  }

  return {
    kind,
    finished,
    points: pts,
    segments,
    liveSegment,
    total: null,
    area: ring ? polygonAreaSqm(ring) : null,
    perimeter: ring ? ringPerimeterMeters(ring) : liveSegment,
    centroid: finished && pts.length >= 3 ? polygonCentroid(pts) : null,
    ring,
    canFinish: pts.length >= 3,
  }
}
