// 图源缩略图：用现有瓦片下载管线拼一张真实预览图，不新增数据源、不改 Rust 侧。
//
// 取 z2 的中间两行（x 0..3, y 1..2）拼成 1024×512 的 2:1 世界主要陆地视图，
// 正好适合卡片比例；缩到 160×80 后以 dataURL 交给 <img> 显示。
// 这些瓦片与地图实际浏览共用同一份磁盘缓存，命中缓存时不会请求源站。

import { tilesBridge } from '@/bridge/tiles'

const PREVIEW_Z = 2
const PREVIEW_X = [0, 1, 2, 3]
const PREVIEW_Y = [1, 2]
const TILE = 256
const OUT_W = 160
const OUT_H = 80
const MAX_CACHE = 40

/** 结果缓存（含 null：失败也记下来，避免反复打源站）。Map 保持插入顺序，便于淘汰最早项。 */
const cache = new Map<string, string | null>()
/** 同一图源的并发请求合并成一次。 */
const inflight = new Map<string, Promise<string | null>>()

/** 瓦片字节 → 可绘制图片；空数组 / 解码失败返回 null，由调用方留白。 */
function toImage(bytes: number[]): Promise<HTMLImageElement | null> {
  if (!bytes?.length) return Promise.resolve(null)
  return new Promise((resolve) => {
    // 不指定 type：图源既有 PNG 也有 JPEG，交给浏览器按内容嗅探。
    const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)]))
    const img = new Image()
    img.onload = () => {
      URL.revokeObjectURL(url)
      resolve(img)
    }
    img.onerror = () => {
      URL.revokeObjectURL(url)
      resolve(null)
    }
    img.src = url
  })
}

async function build(sourceId: string): Promise<string | null> {
  const jobs: Promise<{ x: number; y: number; img: HTMLImageElement | null }>[] = []
  for (const y of PREVIEW_Y) {
    for (const x of PREVIEW_X) {
      jobs.push(
        tilesBridge
          .getTile(sourceId, PREVIEW_Z, x, y)
          .then(toImage)
          .then((img) => ({ x, y, img }))
          .catch(() => ({ x, y, img: null })),
      )
    }
  }
  const tiles = await Promise.all(jobs)
  // 一张都拿不到就判定失败，UI 降级为分类图标占位。
  if (!tiles.some((t) => t.img)) return null

  const canvas = document.createElement('canvas')
  canvas.width = OUT_W
  canvas.height = OUT_H
  const ctx = canvas.getContext('2d')
  if (!ctx) return null
  const scale = OUT_W / (PREVIEW_X.length * TILE)
  for (const t of tiles) {
    if (!t.img) continue
    const sx = (t.x - PREVIEW_X[0]) * TILE * scale
    const sy = (t.y - PREVIEW_Y[0]) * TILE * scale
    ctx.drawImage(t.img, sx, sy, TILE * scale, TILE * scale)
  }
  return canvas.toDataURL('image/png')
}

/** 返回图源预览图 dataURL；失败返回 null。带并发去重与简单 LRU。 */
export function getThumbnail(sourceId: string): Promise<string | null> {
  if (cache.has(sourceId)) return Promise.resolve(cache.get(sourceId) ?? null)
  const pending = inflight.get(sourceId)
  if (pending) return pending

  const p = build(sourceId)
    .then((url) => {
      cache.delete(sourceId)
      cache.set(sourceId, url)
      while (cache.size > MAX_CACHE) {
        const oldest = cache.keys().next().value
        if (oldest === undefined) break
        cache.delete(oldest)
      }
      inflight.delete(sourceId)
      return url
    })
    .catch(() => {
      inflight.delete(sourceId)
      return null
    })
  inflight.set(sourceId, p)
  return p
}

/** 清空瓦片缓存后调用，让缩略图随新缓存重建。 */
export function clearThumbnailCache() {
  cache.clear()
}
