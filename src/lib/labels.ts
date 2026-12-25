// 图层名称标注：推断要素中用于文字标签的字段（内置专题数据与导入数据共用）。

import type { FeatureCollection } from '@/types'

/** 常见名称字段，按优先级从高到低尝试。 */
export const LABEL_FIELDS = [
  'name', 'NAME', 'Name', '名称', 'title', 'TITLE', 'Title',
  'label', 'LABEL', 'name_zh', 'name:zh', 'name_en',
] as const

/**
 * 从 FeatureCollection 里挑出最合适的标注字段：优先命中常见字段名，
 * 否则取第一个大多数字符串字段。找不到返回 null（该图层不显示标注）。
 */
export function pickLabelProperty(fc: FeatureCollection | null | undefined): string | null {
  const features = fc?.features
  if (!features?.length) return null
  const sample = features.slice(0, 200)
  for (const key of LABEL_FIELDS) {
    for (const f of sample) {
      const v = f.properties?.[key]
      if (typeof v === 'string' && v.trim()) return key
    }
  }
  // 兜底：统计字符串字段出现次数，跳过常见非名称字段
  const skip = new Set(['id', 'ID', 'fid', 'FID', 'osm', 'ref', 'wikidata', 'source', 'category', 'batch'])
  const counts = new Map<string, number>()
  for (const f of sample) {
    for (const [k, v] of Object.entries(f.properties ?? {})) {
      if (skip.has(k) || typeof v !== 'string' || !v.trim()) continue
      counts.set(k, (counts.get(k) ?? 0) + 1)
    }
  }
  let best: string | null = null
  let bestCount = 0
  for (const [k, c] of counts) {
    if (c > bestCount) {
      best = k
      bestCount = c
    }
  }
  return bestCount >= Math.max(1, Math.ceil(sample.length * 0.3)) ? best : null
}
