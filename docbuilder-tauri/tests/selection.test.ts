import { describe, expect, it } from 'vitest'
import type { ContentItem, HistoryOp } from '../shared/types/doc'
import { clampGroupDelta, intersects, itemBounds, itemMoved, redoTarget, undoTarget } from '../app/utils/selection'

describe('selezione multipla', () => {
  it('intersects riconosce sovrapposizioni e bordi che si toccano', () => {
    expect(intersects([0, 0, 10, 10], [5, 5, 20, 20])).toBe(true)
    expect(intersects([0, 0, 10, 10], [10, 0, 20, 10])).toBe(true)
    expect(intersects([0, 0, 10, 10], [11, 0, 20, 10])).toBe(false)
    expect(intersects([10, 10, 0, 0], [5, 5, 6, 6])).toBe(true)
  })
  it('itemBounds e itemMoved valgono per testo, rettangoli e linee', () => {
    const line = { type: 'line', id: 'l', page: 1, x1: 10, y1: 50, x2: 4, y2: 20, width: 1, color: [0, 0, 0], dashed: false } as ContentItem
    expect(itemBounds(line)).toEqual([4, 20, 10, 50])
    expect(itemMoved(line, 1, -2)).toMatchObject({ x1: 11, y1: 48, x2: 5, y2: 18 })
    const rect = { type: 'rect', id: 'r', page: 1, rect: [0, 0, 10, 5], width: 1, stroke: null, fill: null } as ContentItem
    expect(itemMoved(rect, 3, 4)).toMatchObject({ rect: [3, 4, 13, 9] })
  })
  it('clampGroupDelta ferma il gruppo quando il primo elemento arriva al bordo', () => {
    const items = [
      { rect: [10, 10, 50, 30] as [number, number, number, number], pageW: 200, pageH: 100 },
      { rect: [150, 60, 190, 90] as [number, number, number, number], pageW: 200, pageH: 100 }
    ]
    expect(clampGroupDelta(items, 100, 100)).toEqual({ dx: 10, dy: 10 })
    expect(clampGroupDelta(items, -100, -100)).toEqual({ dx: -10, dy: -10 })
    expect(clampGroupDelta(items, 3, -4)).toEqual({ dx: 3, dy: -4 })
  })
  it('clampGroupDelta annulla lo spostamento se il gruppo non entra nella pagina', () => {
    expect(clampGroupDelta([{ rect: [0, 0, 300, 10], pageW: 200, pageH: 100 }], 5, 5)).toEqual({ dx: 0, dy: 5 })
  })
})

describe('annulla e ripristina a gruppi', () => {
  const op = (batch?: number): HistoryOp => ({ kind: 'headerFooter', value: null, batch })
  const h = [op(), op(1), op(1), op(1), op(), op(2), op(2)]
  it('annulla un intero gruppo in un passo', () => {
    expect(undoTarget(h, 7)).toBe(5)
    expect(undoTarget(h, 5)).toBe(4)
    expect(undoTarget(h, 4)).toBe(1)
    expect(undoTarget(h, 1)).toBe(0)
    expect(undoTarget(h, 0)).toBe(0)
  })
  it('ripristina un intero gruppo in un passo', () => {
    expect(redoTarget(h, 0)).toBe(1)
    expect(redoTarget(h, 1)).toBe(4)
    expect(redoTarget(h, 4)).toBe(5)
    expect(redoTarget(h, 5)).toBe(7)
  })
  it('due gruppi di fila con numeri diversi restano separati', () => {
    const two = [op(1), op(1), op(2), op(2)]
    expect(undoTarget(two, 4)).toBe(2)
    expect(redoTarget(two, 2)).toBe(4)
  })
})
