// 图层样式解析：把 LayerStyle 里的可缺省字段补成实际渲染值。
// 旧工程只有 color / opacity / width 时，线、点、面都回退到旧行为；
// 新绘制的要素与样式面板修改会写入完整字段（填充与边线分离、线型、外描边）。

import type { DashStyle, GeometryKind, LayerStyle } from '@/types'
import { DEFAULT_STYLE } from '@/types'

export const DASH_OPTIONS: { value: DashStyle; label: string }[] = [
  { value: 'solid', label: '实线' },
  { value: 'dashed', label: '虚线' },
  { value: 'dotted', label: '点线' },
]

/** 外描边颜色只有白 / 深两种，盖住深浅底图即可 */
export const CASING_COLORS: { value: string; label: string }[] = [
  { value: '#ffffff', label: '白' },
  { value: '#1f2937', label: '深' },
]

export const CASING_WHITE = '#ffffff'
export const CASING_DARK = '#1f2937'

export const DEFAULT_CASING_COLOR = '#ffffff'

export type CasingChoice = 'none' | 'light' | 'dark'

/** 把「开关 + 颜色」折叠成三选一：无 / 白边 / 深边 */
export function casingChoice(on: boolean, color: string | undefined): CasingChoice {
  if (!on) return 'none'
  return color === CASING_DARK ? 'dark' : 'light'
}

/** 样式面板档位（阶段 32）：隐藏 px / 百分比，只选有限档位，精确值收进「更多」。 */
export interface StylePreset {
  label: string
  value: number
}

/** 线宽档位（px） */
export const LINE_WIDTH_PRESETS: StylePreset[] = [
  { label: '细', value: 1 },
  { label: '标准', value: 2 },
  { label: '粗', value: 3.5 },
  { label: '特粗', value: 6 },
]

/** 面边线宽档位（px）；0 = 无边框 */
export const AREA_STROKE_PRESETS: StylePreset[] = [
  { label: '无', value: 0 },
  { label: '细', value: 1 },
  { label: '标准', value: 2 },
  { label: '粗', value: 4 },
]

/** 点大小档位（写入 style.width，实际半径 = width + 2） */
export const POINT_SIZE_PRESETS: StylePreset[] = [
  { label: '小', value: 1 },
  { label: '中', value: 2 },
  { label: '大', value: 4 },
  { label: '特大', value: 7 },
]

/** 不透明度档位（0–1；0.95 与线 / 点默认值对齐） */
export const OPACITY_PRESETS: StylePreset[] = [
  { label: '不透明', value: 0.95 },
  { label: '稍淡', value: 0.8 },
  { label: '半透', value: 0.6 },
  { label: '很淡', value: 0.4 },
]

/** 面填充浓度档位（0–1；0.22 与面默认填充对齐） */
export const FILL_PRESETS: StylePreset[] = [
  { label: '淡', value: 0.12 },
  { label: '标准', value: 0.22 },
  { label: '浓', value: 0.38 },
  { label: '实', value: 0.6 },
]

/** 当前值最接近且在容差内的档位序号；不在任何档位上返回 -1（旧工程的非标准值不高亮、也不改动）。 */
export function presetIndex(presets: StylePreset[], value: number, tol: number): number {
  let best = -1
  let bestDiff = Infinity
  for (let i = 0; i < presets.length; i++) {
    const d = Math.abs(presets[i].value - value)
    if (d < bestDiff) {
      bestDiff = d
      best = i
    }
  }
  return bestDiff <= tol ? best : -1
}

/** 外描边在主线两侧各多出的线宽（px） */
export const CASING_EXTRA = 1.6

/** line-dasharray 的数值按线宽缩放：虚线 2.6 倍线宽 / 空隙 1.8 倍；点线用圆帽画圆点 */
export function dashArray(dash: DashStyle | undefined): number[] | undefined {
  if (dash === 'dashed') return [2.6, 1.8]
  if (dash === 'dotted') return [0.1, 2]
  return undefined
}

export interface PointPaint {
  color: string
  opacity: number
  radius: number
}

export interface LinePaint {
  color: string
  opacity: number
  width: number
  dash: DashStyle
  casing: boolean
  casingColor: string
}

export interface AreaPaint {
  fillColor: string
  fillOpacity: number
  strokeColor: string
  strokeOpacity: number
  strokeWidth: number
  strokeDash: DashStyle
  strokeCasing: boolean
  casingColor: string
}

export function resolvePointStyle(s: LayerStyle | undefined): PointPaint {
  const style = s ?? DEFAULT_STYLE
  return {
    color: style.color,
    opacity: style.opacity,
    radius: Math.max(3, style.width + 2),
  }
}

export function resolveLineStyle(s: LayerStyle | undefined): LinePaint {
  const style = s ?? DEFAULT_STYLE
  return {
    color: style.color,
    opacity: style.opacity,
    width: style.width,
    dash: style.dash ?? 'solid',
    casing: !!style.casing,
    casingColor: style.casingColor ?? DEFAULT_CASING_COLOR,
  }
}

export function resolveAreaStyle(s: LayerStyle | undefined): AreaPaint {
  const style = s ?? DEFAULT_STYLE
  const hasSplit =
    style.fillColor != null || style.fillOpacity != null ||
    style.strokeColor != null || style.strokeOpacity != null || style.strokeWidth != null
  return {
    fillColor: style.fillColor ?? style.color,
    fillOpacity: style.fillOpacity ?? style.opacity,
    strokeColor: style.strokeColor ?? style.color,
    // 旧工程：面边线沿用 opacity；新工程边线单独有 strokeOpacity
    strokeOpacity: style.strokeOpacity ?? (hasSplit ? 1 : style.opacity),
    strokeWidth: style.strokeWidth ?? style.width,
    strokeDash: style.strokeDash ?? style.dash ?? 'solid',
    strokeCasing: !!style.strokeCasing,
    casingColor: style.casingColor ?? DEFAULT_CASING_COLOR,
  }
}

export function isAreaKind(kind: GeometryKind): boolean {
  return kind === 'Polygon' || kind === 'MultiPolygon'
}

export function isLineKind(kind: GeometryKind): boolean {
  return kind === 'LineString' || kind === 'MultiLineString'
}

/** MapLibre 的 geometry-type 表达式把 Multi* 归一成 Point / LineString / Polygon */
export function geoTypeOf(kind: GeometryKind): 'Point' | 'LineString' | 'Polygon' {
  if (isAreaKind(kind)) return 'Polygon'
  if (isLineKind(kind)) return 'LineString'
  return 'Point'
}

/**
 * 同一几何大类只保留一个代表 kind：MapLibre 的 geometry-type 会把 Multi* 归一到
 * Point / LineString / Polygon，若图层同时含 Polygon 与 MultiPolygon（导入常见），
 * 逐个 kind 建层会让填充与边线叠加渲染两份、浓度翻倍。渲染与标注都按此表只建一次。
 */
export function uniqueFamilies(kinds: GeometryKind[]): { kind: GeometryKind; geo: 'Point' | 'LineString' | 'Polygon' }[] {
  const seen = new Set<string>()
  const out: { kind: GeometryKind; geo: 'Point' | 'LineString' | 'Polygon' }[] = []
  for (const kind of kinds) {
    const geo = geoTypeOf(kind)
    if (seen.has(geo)) continue
    seen.add(geo)
    out.push({ kind, geo })
  }
  return out
}

/** 新绘制 / 新导入图层的默认样式：面默认「细边线 + 淡填充」，不会把底图盖死。 */
export function defaultStyleForKind(kind: GeometryKind, color: string): LayerStyle {
  if (isAreaKind(kind)) {
    return {
      color,
      opacity: 0.22,
      width: 2,
      showLabels: false,
      fillColor: color,
      fillOpacity: 0.22,
      strokeColor: color,
      strokeOpacity: 1,
      strokeWidth: 2,
      strokeDash: 'solid',
      strokeCasing: false,
      dash: 'solid',
      casing: false,
      casingColor: DEFAULT_CASING_COLOR,
    }
  }
  if (isLineKind(kind)) {
    return {
      color,
      opacity: 0.95,
      width: 2,
      showLabels: false,
      dash: 'solid',
      casing: false,
      casingColor: DEFAULT_CASING_COLOR,
    }
  }
  return {
    color,
    opacity: 0.9,
    width: 2,
    showLabels: false,
  }
}
