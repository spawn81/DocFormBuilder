import { describe, expect, it } from 'vitest'
import { alignGuides, clampRect, fontStyleOf, moveRect, normalize, resizeRect, snap } from '../app/utils/geometry'

describe('geometria', () => {
  it('normalize ordina gli angoli', () => {
    expect(normalize([10, 20, 5, 2])).toEqual([5, 2, 10, 20])
  })
  it('snap arrotonda alla griglia, 0 la disattiva', () => {
    expect(snap(13, 5)).toBe(15)
    expect(snap(13, 0)).toBe(13)
  })
  it('clampRect tiene il rettangolo nella pagina', () => {
    expect(clampRect([-5, -5, 95, 15], 200, 100)).toEqual([0, 0, 100, 20])
    expect(clampRect([150, 90, 250, 110], 200, 100)).toEqual([100, 80, 200, 100])
  })
  it('resizeRect rispetta la dimensione minima', () => {
    expect(resizeRect([0, 0, 100, 20], 'e', -200, 0, 6)).toEqual([0, 0, 6, 20])
    expect(resizeRect([0, 0, 100, 20], 'n', 0, 10)).toEqual([0, 0, 100, 30])
    expect(resizeRect([0, 0, 100, 20], 'sw', 10, -5)).toEqual([10, -5, 100, 20])
  })
  it('alignGuides aggancia i bordi vicini', () => {
    const g = alignGuides([102, 50, 202, 70], [[100, 0, 160, 10]], 4)
    expect(g.dx).toBe(-2)
    expect(g.x).toContain(100)
    expect(alignGuides([300, 50, 400, 70], [[100, 0, 160, 10]], 4).dx).toBe(0)
  })
  it('moveRect sposta senza cambiare la dimensione', () => {
    expect(moveRect([0, 0, 10, 5], 3, 4)).toEqual([3, 4, 13, 9])
  })
  it('fontStyleOf riconosce grassetto, corsivo e stretto', () => {
    const s = fontStyleOf('ArialNarrow-BoldItalic')
    expect([s.bold, s.italic, s.narrow, s.family.includes('Arial')]).toEqual([true, true, true, true])
    expect(fontStyleOf('TimesNewRomanPSMT').family).toContain('Times')
    expect(fontStyleOf('').bold).toBe(false)
  })
})
