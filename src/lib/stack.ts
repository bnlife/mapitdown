// 统一图层栈的纯函数工具。
// 约定：数组头部 = 渲染最上方；`r:<id>` 瓦片叠加层，`v:<id>` GeoJSON 图层。

export type StackKind = 'raster' | 'vector'

export interface StackEntry {
  kind: StackKind
  id: string
}

export function rasterKey(id: string): string {
  return `r:${id}`
}

export function vectorKey(id: string): string {
  return `v:${id}`
}

export function parseKey(key: string): StackEntry | null {
  if (key.startsWith('r:')) return { kind: 'raster', id: key.slice(2) }
  if (key.startsWith('v:')) return { kind: 'vector', id: key.slice(2) }
  return null
}

/** 上移（delta=-1）/下移（delta=1），越界时原样返回。 */
export function moveKey(keys: string[], key: string, delta: number): string[] {
  const i = keys.indexOf(key)
  const j = i + delta
  if (i < 0 || j < 0 || j >= keys.length) return keys
  const out = keys.slice()
  ;[out[i], out[j]] = [out[j], out[i]]
  return out
}

/** 把 key 移动到数组的最终索引（先删除再插入，越界钳制）；位置未变时返回原数组引用。 */
export function moveKeyTo(keys: string[], key: string, toIndex: number): string[] {
  const from = keys.indexOf(key)
  if (from < 0) return keys
  const to = Math.max(0, Math.min(keys.length - 1, toIndex))
  if (to === from) return keys
  const out = keys.slice()
  out.splice(from, 1)
  out.splice(to, 0, key)
  return out
}

/** 头部在上 → 按 MapLibre addLayer 的调用顺序（自下而上）应反转。 */
export function bottomUp(keys: string[]): string[] {
  return keys.slice().reverse()
}

/** 清理失效键，并把新实体补到栈顶。返回是否发生变化。 */
export function reconcileKeys(keys: string[], valid: Set<string>, additions: string[]): string[] {
  const next = keys.filter((k) => valid.has(k))
  const seen = new Set(next)
  const missing = additions.filter((k) => valid.has(k) && !seen.has(k))
  if (missing.length) next.unshift(...missing)
  return next
}
