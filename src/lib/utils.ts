import { type ClassValue, clsx } from 'clsx'
import { twMerge } from 'tailwind-merge'

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs))
}

/** 数字格式化：距离 / 面积 / 字节 */
export function formatDistance(meters: number): string {
  if (!isFinite(meters)) return '—'
  if (meters < 1000) return `${meters.toFixed(1)} m`
  return `${(meters / 1000).toFixed(2)} km`
}

export function formatArea(sqm: number): string {
  if (!isFinite(sqm)) return '—'
  if (sqm < 1_000_000) return `${sqm.toFixed(0)} m²`
  return `${(sqm / 1_000_000).toFixed(2)} km²`
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`
}

/**
 * 坐标紧凑文本：只保留数值（纬度在前、逗号分隔），供光标旁提示使用。
 * 例：formatCoord(107.6211, 29.4137) → "29.4137, 107.6211"
 */
export function formatCoord(lng: number, lat: number): string {
  return `${lat.toFixed(4)}, ${lng.toFixed(4)}`
}
