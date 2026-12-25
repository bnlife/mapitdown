import { describe, it, expect } from 'vitest'
import { cn, formatDistance, formatArea, formatBytes, formatCoord } from '@/lib/utils'

describe('cn', () => {
  it('merges conflicting tailwind classes', () => {
    expect(cn('px-2', 'px-4')).toBe('px-4')
  })
  it('handles conditional classes', () => {
    expect(cn('text-sm', false && 'hidden', 'font-medium')).toBe('text-sm font-medium')
  })
})

describe('formatters', () => {
  it('distance uses m then km', () => {
    expect(formatDistance(12.34)).toBe('12.3 m')
    expect(formatDistance(2500)).toBe('2.50 km')
  })
  it('area uses m² then km²', () => {
    expect(formatArea(500)).toBe('500 m²')
    expect(formatArea(2_500_000)).toBe('2.50 km²')
  })
  it('bytes scale', () => {
    expect(formatBytes(512)).toBe('512 B')
    expect(formatBytes(2048)).toBe('2.0 KB')
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.0 MB')
  })
  it('coord keeps numeric values only (lat, lng)', () => {
    expect(formatCoord(120.5, -30.25)).toBe('-30.2500, 120.5000')
    expect(formatCoord(107.6211, 29.4137)).toBe('29.4137, 107.6211')
  })
})
