import { describe, it, expect } from 'vitest'
import { moveKeyTo } from '@/lib/stack'

describe('moveKeyTo', () => {
  const keys = ['r:a', 'v:b', 'r:c']

  it('moves a key downward to the target final index', () => {
    expect(moveKeyTo(keys, 'r:a', 1)).toEqual(['v:b', 'r:a', 'r:c'])
    expect(moveKeyTo(keys, 'r:a', 2)).toEqual(['v:b', 'r:c', 'r:a'])
  })

  it('moves a key upward to the target final index', () => {
    expect(moveKeyTo(keys, 'r:c', 0)).toEqual(['r:c', 'r:a', 'v:b'])
    expect(moveKeyTo(keys, 'r:c', 1)).toEqual(['r:a', 'r:c', 'v:b'])
  })

  it('returns the same array reference when position is unchanged or key is absent', () => {
    expect(moveKeyTo(keys, 'v:b', 1)).toBe(keys)
    expect(moveKeyTo(keys, 'v:missing', 0)).toBe(keys)
  })

  it('clamps out-of-range target indices', () => {
    expect(moveKeyTo(keys, 'r:a', 99)).toEqual(['v:b', 'r:c', 'r:a'])
    expect(moveKeyTo(keys, 'r:c', -5)).toEqual(['r:c', 'r:a', 'v:b'])
  })
})
