// 手绘笔迹后处理（全部在屏幕像素空间完成，最后再转回经纬度）：
// 采样平滑 → 抽稀简化 → 参照磁吸替换 → 闭合判定（首尾相交裁掉多余笔头笔尾，端点吸附兜底）。

import { SnapIndex, type XY } from './snap'

export type { XY }

export interface SnapAttach {
  pathId: number
  s: number
}

export interface StrokeSample {
  /** 笔尖实际显示位置（吸附时为吸附点） */
  x: number
  y: number
  snap: SnapAttach | null
}

/** 总长过短视为误触 */
export const MIN_STROKE_LEN = 8
/** 端点吸附闭合的最大间距（屏幕像素） */
export const SNAP_CLOSE_DIST = 12
/** 闭合回路的最短周长 */
export const MIN_LOOP_LEN = 30
/** 首尾相交裁剪时允许的最大笔尾长度 */
export const MAX_TAIL_TRIM = 80
/** 首尾相交裁剪时「前缀 + 笔尾」占全笔的最大比例 */
export const MAX_TRIM_RATIO = 1 / 3
/** 闭合面最小面积（屏幕像素²），避免退化细线被当成面 */
const MIN_LOOP_AREA = 16

export type ClosureResult =
  | { kind: 'discard' }
  | { kind: 'open'; pts: XY[] }
  | { kind: 'snap'; loop: XY[] }
  | { kind: 'loop'; loop: XY[]; trimmedHead: number; trimmedTail: number }

export function polylineLength(pts: XY[]): number {
  let total = 0
  for (let i = 1; i < pts.length; i++) total += Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y)
  return total
}

export function dedupeXY(pts: XY[], eps = 0.05): XY[] {
  const out: XY[] = []
  for (const p of pts) {
    const last = out[out.length - 1]
    if (!last || Math.hypot(p.x - last.x, p.y - last.y) > eps) out.push({ x: p.x, y: p.y })
  }
  return out
}

/** 保留首尾的 3 点加权平滑（只用于手绘散点，参照线顶点不动）。 */
export function smoothRun(pts: XY[], passes = 1): XY[] {
  if (pts.length < 3) return pts.map((p) => ({ x: p.x, y: p.y }))
  let cur = pts.map((p) => ({ x: p.x, y: p.y }))
  for (let pass = 0; pass < passes; pass++) {
    const next = cur.map((p) => ({ x: p.x, y: p.y }))
    for (let i = 1; i < cur.length - 1; i++) {
      next[i] = {
        x: (cur[i - 1].x + 2 * cur[i].x + cur[i + 1].x) / 4,
        y: (cur[i - 1].y + 2 * cur[i].y + cur[i + 1].y) / 4,
      }
    }
    cur = next
  }
  return cur
}

function perpDistSq(p: XY, a: XY, b: XY): number {
  const dx = b.x - a.x
  const dy = b.y - a.y
  const l2 = dx * dx + dy * dy
  if (l2 === 0) return (p.x - a.x) ** 2 + (p.y - a.y) ** 2
  const t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / l2
  const tc = Math.max(0, Math.min(1, t))
  const px = a.x + tc * dx
  const py = a.y + tc * dy
  return (p.x - px) ** 2 + (p.y - py) ** 2
}

/** Ramer–Douglas–Peucker 折线抽稀（迭代实现，避免长笔画递归过深）。 */
export function simplifyRDP(pts: XY[], tol: number): XY[] {
  if (pts.length <= 2) return pts.map((p) => ({ x: p.x, y: p.y }))
  const tol2 = tol * tol
  const keep = new Uint8Array(pts.length)
  keep[0] = 1
  keep[pts.length - 1] = 1
  const stack: [number, number][] = [[0, pts.length - 1]]
  while (stack.length) {
    const [i0, i1] = stack.pop()!
    let maxD = -1
    let idx = -1
    for (let i = i0 + 1; i < i1; i++) {
      const d = perpDistSq(pts[i], pts[i0], pts[i1])
      if (d > maxD) {
        maxD = d
        idx = i
      }
    }
    if (idx > 0 && maxD > tol2) {
      keep[idx] = 1
      stack.push([i0, idx], [idx, i1])
    }
  }
  const out: XY[] = []
  for (let i = 0; i < pts.length; i++) if (keep[i]) out.push({ x: pts[i].x, y: pts[i].y })
  return out
}

function cross(ax: number, ay: number, bx: number, by: number): number {
  return ax * by - ay * bx
}

interface Hit {
  t: number
  u: number
  x: number
  y: number
}

/** 两条线段的严格内点相交（端点相交不算）。 */
function properIntersect(p1: XY, p2: XY, p3: XY, p4: XY): Hit | null {
  const rx = p2.x - p1.x
  const ry = p2.y - p1.y
  const sx = p4.x - p3.x
  const sy = p4.y - p3.y
  const den = rx * sy - ry * sx
  if (Math.abs(den) < 1e-9) return null
  const qx = p3.x - p1.x
  const qy = p3.y - p1.y
  const t = (qx * sy - qy * sx) / den
  const u = (qx * ry - qy * rx) / den
  if (t <= 1e-6 || t >= 1 - 1e-6 || u <= 1e-6 || u >= 1 - 1e-6) return null
  return { t, u, x: p1.x + t * rx, y: p1.y + t * ry }
}

/** 两线段是否相交或接触（含平行共线重叠），用于简单多边形自交检查。 */
function segTouch(p1: XY, p2: XY, p3: XY, p4: XY): boolean {
  const rx = p2.x - p1.x
  const ry = p2.y - p1.y
  const sx = p4.x - p3.x
  const sy = p4.y - p3.y
  const den = rx * sy - ry * sx
  const qx = p3.x - p1.x
  const qy = p3.y - p1.y
  if (Math.abs(den) < 1e-12) {
    const rlen = Math.hypot(rx, ry)
    if (rlen < 1e-12) {
      // p1==p2：退化点，看是否落在线段 p3p4 上
      const sl2 = sx * sx + sy * sy
      if (sl2 < 1e-12) return Math.hypot(p1.x - p3.x, p1.y - p3.y) < 1e-6
      const t = ((p1.x - p3.x) * sx + (p1.y - p3.y) * sy) / sl2
      const px = p3.x + t * sx
      const py = p3.y + t * sy
      return t >= -1e-7 && t <= 1 + 1e-7 && Math.hypot(p1.x - px, p1.y - py) < 1e-6
    }
    if (Math.abs(cross(qx, qy, rx, ry)) > 1e-6 * rlen) return false
    const l2 = rx * rx + ry * ry
    const t3 = (qx * rx + qy * ry) / l2
    const t4 = ((p4.x - p1.x) * rx + (p4.y - p1.y) * ry) / l2
    const lo = Math.min(t3, t4)
    const hi = Math.max(t3, t4)
    return hi >= -1e-7 && lo <= 1 + 1e-7
  }
  const t = cross(qx, qy, sx, sy) / den
  const u = cross(qx, qy, rx, ry) / den
  return t >= -1e-7 && t <= 1 + 1e-7 && u >= -1e-7 && u <= 1 + 1e-7
}

/** 顶点不重复的简单多边形检查（按环状相邻关系跳过邻边）。 */
export function isSimplePolygon(ring: XY[]): boolean {
  const n = ring.length
  if (n < 3) return false
  for (let i = 0; i < n; i++) {
    const a = ring[i]
    const b = ring[(i + 1) % n]
    if (Math.hypot(b.x - a.x, b.y - a.y) < 1e-6) return false
  }
  for (let i = 0; i < n; i++) {
    const a1 = ring[i]
    const a2 = ring[(i + 1) % n]
    for (let j = i + 1; j < n; j++) {
      if (j === i || j === (i + 1) % n || (j + 1) % n === i) continue
      if (segTouch(a1, a2, ring[j], ring[(j + 1) % n])) return false
    }
  }
  return true
}

export function polygonArea(ring: XY[]): number {
  let s = 0
  for (let i = 0; i < ring.length; i++) {
    const a = ring[i]
    const b = ring[(i + 1) % ring.length]
    s += a.x * b.y - b.x * a.y
  }
  return Math.abs(s) / 2
}

/**
 * 松手后的闭合判定：
 * 1. 首尾相交（主规则）：找到自交点，保留中间回路，裁掉交点前的前缀与交点后的笔尾；
 * 2. 端点吸附（兜底）：松手点离起点 ≤ 12px 时吸到起点闭合成面；
 * 3. 其余保持开放线；总长过短则丢弃。
 */
export function resolveClosure(input: XY[]): ClosureResult {
  const pts = dedupeXY(input, 0.1)
  if (pts.length < 2) return { kind: 'discard' }
  const total = polylineLength(pts)
  if (total < MIN_STROKE_LEN) return { kind: 'discard' }

  const n = pts.length
  const segCount = n - 1
  const cum: number[] = [0]
  for (let i = 0; i < segCount; i++) {
    cum.push(cum[i] + Math.hypot(pts[i + 1].x - pts[i].x, pts[i + 1].y - pts[i].y))
  }

  interface Cand {
    i: number
    j: number
    x: number
    y: number
    loopLen: number
    head: number
    tail: number
  }
  const cands: Cand[] = []
  if (segCount >= 3) {
    for (let i = 0; i < segCount; i++) {
      for (let j = i + 2; j < segCount; j++) {
        const hit = properIntersect(pts[i], pts[i + 1], pts[j], pts[j + 1])
        if (!hit) continue
        const head = cum[i] + hit.t * (cum[i + 1] - cum[i])
        const tail = total - (cum[j] + hit.u * (cum[j + 1] - cum[j]))
        if (tail > MAX_TAIL_TRIM) continue
        if (head + tail > total * MAX_TRIM_RATIO + 1e-6) continue
        const loopLen = total - head - tail
        if (loopLen < MIN_LOOP_LEN) continue
        cands.push({ i, j, x: hit.x, y: hit.y, loopLen, head, tail })
      }
    }
  }
  cands.sort((a, b) => b.loopLen - a.loopLen)
  for (const c of cands) {
    const loop: XY[] = [{ x: c.x, y: c.y }]
    for (let k = c.i + 1; k <= c.j; k++) loop.push({ x: pts[k].x, y: pts[k].y })
    const ring = dedupeXY(loop, 0.1)
    if (ring.length >= 3 && isSimplePolygon(ring) && polygonArea(ring) >= MIN_LOOP_AREA) {
      return { kind: 'loop', loop: ring, trimmedHead: c.head, trimmedTail: c.tail }
    }
  }

  // 没有合格的相交回路 → 端点吸附兜底
  const first = pts[0]
  const last = pts[n - 1]
  if (Math.hypot(first.x - last.x, first.y - last.y) <= SNAP_CLOSE_DIST && total >= MIN_LOOP_LEN) {
    const ring = pts.slice()
    while (ring.length > 1 && Math.hypot(ring[ring.length - 1].x - ring[0].x, ring[ring.length - 1].y - ring[0].y) <= 0.1) {
      ring.pop()
    }
    if (ring.length >= 3 && isSimplePolygon(ring) && polygonArea(ring) >= MIN_LOOP_AREA) {
      return { kind: 'snap', loop: ring }
    }
  }
  return { kind: 'open', pts }
}

/**
 * 把一次手绘的采样点拼成最终屏幕折线：
 * - 未吸附的连续采样：平滑 + RDP 抽稀；
 * - 吸附到同一条参照线的连续采样：整段替换成参照线自身的顶点（含两端吸附点，按绘制方向取子路径）。
 */
export function stitchStroke(samples: StrokeSample[], index: SnapIndex | null): XY[] {
  const out: XY[] = []
  const push = (p: XY) => {
    const last = out[out.length - 1]
    if (!last || Math.hypot(p.x - last.x, p.y - last.y) > 0.05) out.push({ x: p.x, y: p.y })
  }
  let i = 0
  while (i < samples.length) {
    const s = samples[i]
    if (s.snap && index && s.snap.pathId < index.paths.length) {
      const pathId = s.snap.pathId
      let j = i
      while (j + 1 < samples.length) {
        const nx = samples[j + 1].snap
        if (!nx || nx.pathId !== pathId) break
        j++
      }
      const firstS = s.snap.s
      const lastS = samples[j].snap!.s
      let dir: 1 | -1 | 0 = 0
      if (j > i) {
        let sum = 0
        let prev = firstS
        for (let k = i + 1; k <= j; k++) {
          const cur = samples[k].snap!.s
          sum += index.shortestDelta(pathId, prev, cur)
          prev = cur
        }
        dir = sum >= 0 ? 1 : -1
      }
      for (const p of index.subPath(pathId, firstS, lastS, dir)) push(p)
      i = j + 1
      continue
    }
    let j = i
    while (j + 1 < samples.length && !samples[j + 1].snap) j++
    let run: XY[] = []
    for (let k = i; k <= j; k++) run.push({ x: samples[k].x, y: samples[k].y })
    run = simplifyRDP(smoothRun(run, 1), 0.9)
    for (const p of run) push(p)
    i = j + 1
  }
  // 只去重，不再整体抽稀：参照线顶点必须原样保留（形状才与参照线完全重合）
  return dedupeXY(out, 0.05)
}
