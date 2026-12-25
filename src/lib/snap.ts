// 参照磁吸：把可见矢量线投影到屏幕像素空间后建网格索引，
// 供手绘笔迹就近吸附，并在松手后把吸住的一段还原成参照线自己的顶点。

export interface XY {
  x: number
  y: number
}

export interface RefPath {
  /** 在 SnapIndex.paths 中的下标（同时作为路径 id） */
  id: number
  closed: boolean
  /** 去重后的顶点（闭合路径不重复首点） */
  pts: XY[]
  /** cum[k] = 从起点沿路径到第 k 个顶点的弧长 */
  cum: number[]
  /** 路径总长（闭合路径包含首尾闭合段） */
  total: number
}

export interface SnapHit {
  pathId: number
  /** 吸附点在路径上的弧长位置 */
  s: number
  x: number
  y: number
  dist: number
  seg: number
  t: number
}

const CELL = 24
const DEDUPE_EPS = 0.05

function dedupeXY(pts: XY[], eps = DEDUPE_EPS): XY[] {
  const out: XY[] = []
  for (const p of pts) {
    const last = out[out.length - 1]
    if (!last || Math.hypot(p.x - last.x, p.y - last.y) > eps) out.push({ x: p.x, y: p.y })
  }
  return out
}

export function makeRefPath(id: number, raw: XY[], closed: boolean): RefPath | null {
  let pts = dedupeXY(raw.map((p) => ({ x: p.x, y: p.y })))
  if (closed) {
    while (pts.length > 1 && Math.hypot(pts[0].x - pts[pts.length - 1].x, pts[0].y - pts[pts.length - 1].y) <= DEDUPE_EPS) {
      pts.pop()
    }
  }
  if (pts.length < (closed ? 3 : 2)) return null
  const cum: number[] = [0]
  let total = 0
  const segCount = closed ? pts.length : pts.length - 1
  for (let i = 0; i < segCount; i++) {
    const a = pts[i]
    const b = pts[(i + 1) % pts.length]
    total += Math.hypot(b.x - a.x, b.y - a.y)
    if (i + 1 < pts.length) cum.push(total)
  }
  if (total < 0.5) return null
  return { id, closed, pts, cum, total }
}

interface SegRef {
  path: number
  seg: number
  minx: number
  miny: number
  maxx: number
  maxy: number
}

function clamp(v: number, lo: number, hi: number): number {
  return v < lo ? lo : v > hi ? hi : v
}

export interface GridClip {
  minX: number
  minY: number
  maxX: number
  maxY: number
}

export class SnapIndex {
  readonly paths: RefPath[]
  private readonly cell: number
  private readonly segs: SegRef[] = []
  private readonly grid = new Map<string, number[]>()
  private readonly stamps: Int32Array
  private stamp = 0

  /**
   * @param clip 只把落在该屏幕范围（如视口外扩一圈）内的网格单元入索引，
   *             避免跨越整张地图的长线段在放大后插入成千上万个无用单元。
   */
  constructor(paths: RefPath[], cell = CELL, clip?: GridClip) {
    this.paths = paths
    this.cell = cell
    const clipCx0 = clip ? Math.floor(clip.minX / cell) : -Infinity
    const clipCx1 = clip ? Math.floor(clip.maxX / cell) : Infinity
    const clipCy0 = clip ? Math.floor(clip.minY / cell) : -Infinity
    const clipCy1 = clip ? Math.floor(clip.maxY / cell) : Infinity
    for (let pi = 0; pi < paths.length; pi++) {
      const p = paths[pi]
      const n = p.pts.length
      const segCount = p.closed ? n : n - 1
      for (let s = 0; s < segCount; s++) {
        const a = p.pts[s]
        const b = p.pts[(s + 1) % n]
        const minx = Math.min(a.x, b.x)
        const maxx = Math.max(a.x, b.x)
        const miny = Math.min(a.y, b.y)
        const maxy = Math.max(a.y, b.y)
        const cx0 = Math.max(Math.floor(minx / cell), clipCx0)
        const cx1 = Math.min(Math.floor(maxx / cell), clipCx1)
        const cy0 = Math.max(Math.floor(miny / cell), clipCy0)
        const cy1 = Math.min(Math.floor(maxy / cell), clipCy1)
        if (cx0 > cx1 || cy0 > cy1) continue
        const idx = this.segs.length
        this.segs.push({ path: pi, seg: s, minx, miny, maxx, maxy })
        for (let cx = cx0; cx <= cx1; cx++) {
          for (let cy = cy0; cy <= cy1; cy++) {
            const key = `${cx}:${cy}`
            const arr = this.grid.get(key)
            if (arr) arr.push(idx)
            else this.grid.set(key, [idx])
          }
        }
      }
    }
    this.stamps = new Int32Array(this.segs.length)
  }

  /** 查询离 (x,y) 最近且不超过 maxDist 的线段上的点；找不到返回 null。 */
  nearest(x: number, y: number, maxDist: number): SnapHit | null {
    if (maxDist <= 0 || this.segs.length === 0) return null
    const cx = Math.floor(x / this.cell)
    const cy = Math.floor(y / this.cell)
    const reach = Math.floor(maxDist / this.cell) + 1
    this.stamp++
    const mark = this.stamp
    let best: SnapHit | null = null
    let bestD = maxDist + 1e-9
    for (let ix = cx - reach; ix <= cx + reach; ix++) {
      for (let iy = cy - reach; iy <= cy + reach; iy++) {
        const arr = this.grid.get(`${ix}:${iy}`)
        if (!arr) continue
        for (const si of arr) {
          if (this.stamps[si] === mark) continue
          this.stamps[si] = mark
          const sg = this.segs[si]
          const p = this.paths[sg.path]
          const a = p.pts[sg.seg]
          const b = p.pts[(sg.seg + 1) % p.pts.length]
          const dx = b.x - a.x
          const dy = b.y - a.y
          const l2 = dx * dx + dy * dy
          let t = l2 > 0 ? ((x - a.x) * dx + (y - a.y) * dy) / l2 : 0
          t = clamp(t, 0, 1)
          const px = a.x + t * dx
          const py = a.y + t * dy
          const d = Math.hypot(x - px, y - py)
          if (d < bestD) {
            const segStart = p.cum[sg.seg]
            const segLen = sg.seg + 1 < p.pts.length ? p.cum[sg.seg + 1] - segStart : p.total - segStart
            bestD = d
            best = { pathId: sg.path, s: segStart + t * segLen, x: px, y: py, dist: d, seg: sg.seg, t }
          }
        }
      }
    }
    return best
  }

  /** 闭合路径上的有向最短弧长差；开放路径直接相减。 */
  shortestDelta(pathId: number, from: number, to: number): number {
    const p = this.paths[pathId]
    let d = to - from
    if (p.closed) {
      d = ((d % p.total) + p.total) % p.total
      if (d > p.total / 2) d -= p.total
    }
    return d
  }

  /** 路径上弧长 s 处的点（线性插值），超出范围时钳制。 */
  pointAt(pathId: number, s: number): XY {
    return this.pointAtPath(this.paths[pathId], clamp(s, 0, this.paths[pathId].total))
  }

  private pointAtPath(p: RefPath, s: number): XY {
    const n = p.pts.length
    if (s <= 0) return { ...p.pts[0] }
    if (s >= p.total - 1e-9) return p.closed ? { ...p.pts[0] } : { ...p.pts[n - 1] }
    const segCount = p.closed ? n : n - 1
    for (let k = 0; k < segCount; k++) {
      const start = p.cum[k]
      const end = k + 1 < n ? p.cum[k + 1] : p.total
      if (s <= end + 1e-9) {
        const a = p.pts[k]
        const b = p.pts[(k + 1) % n]
        const t = end > start ? (s - start) / (end - start) : 0
        return { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t }
      }
    }
    return { ...p.pts[n - 1] }
  }

  /**
   * 取路径上从弧长 s0 到 s1 的子路径（含两端吸附点）。
   * dir = 1 正向 / -1 反向 / 0 自动（闭合取较短一侧，开放按起止先后）。
   */
  subPath(pathId: number, s0: number, s1: number, dir: 1 | -1 | 0 = 0): XY[] {
    const p = this.paths[pathId]
    if (!p) return []
    const a = clamp(s0, 0, p.total)
    const b = clamp(s1, 0, p.total)
    let d: 1 | -1 = 1
    if (dir === 0) {
      if (p.closed) {
        const fwd = ((b - a) % p.total + p.total) % p.total
        d = fwd <= p.total - fwd ? 1 : -1
      } else {
        d = b >= a ? 1 : -1
      }
    } else {
      d = dir
    }
    const out: XY[] = [this.pointAtPath(p, a)]
    const n = p.pts.length
    if (d === 1) {
      let end = b
      if (p.closed && end < a) end += p.total
      const items: { pos: number; pt: XY }[] = []
      for (let k = 0; k < n; k++) {
        const c = p.cum[k]
        let pos: number
        if (p.closed) {
          let r = c - a
          if (r <= 1e-9) r += p.total
          pos = a + r
        } else {
          pos = c
        }
        if (pos > a + 1e-9 && pos < end - 1e-9) items.push({ pos, pt: { ...p.pts[k] } })
      }
      items.sort((u, v) => u.pos - v.pos)
      for (const it of items) out.push(it.pt)
      out.push(this.pointAtPath(p, b))
    } else {
      const back = p.closed ? ((a - b) % p.total + p.total) % p.total : a - b
      const items: { dist: number; pt: XY }[] = []
      for (let k = 0; k < n; k++) {
        const c = p.cum[k]
        let r: number
        if (p.closed) {
          r = a - c
          if (r <= 1e-9) r += p.total
        } else {
          r = a - c
        }
        if (r > 1e-9 && r < back - 1e-9) items.push({ dist: r, pt: { ...p.pts[k] } })
      }
      items.sort((u, v) => u.dist - v.dist)
      for (const it of items) out.push(it.pt)
      out.push(this.pointAtPath(p, b))
    }
    return dedupeXY(out)
  }
}
