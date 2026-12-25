import { describe, it, expect } from 'vitest'
import { pickLabelProperty } from '@/lib/labels'
import type { FeatureCollection } from '@/types'

function fc(propsList: Record<string, unknown>[]): FeatureCollection {
  return {
    type: 'FeatureCollection',
    features: propsList.map((properties) => ({
      type: 'Feature',
      geometry: { type: 'Point', coordinates: [116, 39] },
      properties,
    })),
  }
}

describe('名称标注字段推断', () => {
  it('优先使用 name 字段（内置文物与国家数据）', () => {
    expect(pickLabelProperty(fc([
      { name: '悬空寺', category: '古建筑' },
      { name: '云冈石窟', name_en: 'Yungang Grottoes' },
    ]))).toBe('name')
  })

  it('支持中文/英文常见字段与大写别名', () => {
    expect(pickLabelProperty(fc([{ 名称: '紫禁城' }]))).toBe('名称')
    expect(pickLabelProperty(fc([{ NAME: 'Forbidden City' }]))).toBe('NAME')
    expect(pickLabelProperty(fc([{ title: '西湖' }]))).toBe('title')
  })

  it('没有常见字段时回退到大面积出现的字符串字段，跳过元数据列', () => {
    expect(pickLabelProperty(fc([
      { poi: '甲', id: '1', source: 'x' },
      { poi: '乙', id: '2', source: 'y' },
      { poi: '丙', id: '3', source: 'z' },
    ]))).toBe('poi')
  })

  it('空集合或只有数字/稀疏字符串字段时返回 null', () => {
    expect(pickLabelProperty(null)).toBeNull()
    expect(pickLabelProperty(fc([]))).toBeNull()
    expect(pickLabelProperty(fc([
      { count: 12, osm: 'node/1' },
      { count: 30, osm: 'node/2' },
    ]))).toBeNull()
    // 只在极少数要素上出现的字符串不当作名称字段
    expect(pickLabelProperty(fc([
      { count: 1 }, { count: 2 }, { count: 3 }, { count: 4, note: '孤例' },
    ]))).toBeNull()
  })
})
