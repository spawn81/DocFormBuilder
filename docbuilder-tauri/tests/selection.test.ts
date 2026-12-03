import { describe, expect, it } from 'vitest'
import type { ContentItem, HistoryOp } from '../shared/types/doc'
import { historyFromRequest, reduceContentDeleted, reduceContentOffsets, toExportRequest } from '../app/utils/fieldModel'
import { clampGroupDelta, contains, intersects, isBorderOf, isContentKey, itemBounds, itemMoved, pathKey, redoTarget, runBounds, runKey, undoTarget } from '../app/utils/selection'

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

describe('contenuto originale', () => {
  it('runBounds comprende discendenti e ascendenti del testo', () => {
    const r = { index: 0, text: 'x', font: 'F', baseFont: 'F', size: 10, x: 50, y: 100, width: 80, fragments: 1 }
    expect(runBounds(r)).toEqual([50, 97.8, 130, 108.5])
  })
  it('contains vuole l\'elemento per intero dentro il rettangolo', () => {
    expect(contains([0, 0, 100, 100], [10, 10, 20, 20])).toBe(true)
    expect(contains([0, 0, 100, 100], [90, 90, 110, 95])).toBe(false)
  })
  it('isBorderOf segue la regola del motore: da 2 pt dentro a 5 pt fuori', () => {
    expect(isBorderOf([9, 9, 111, 31], [10, 10, 110, 30])).toBe(true)
    expect(isBorderOf([10, 10, 110, 30], [10, 10, 110, 30])).toBe(true)
    expect(isBorderOf([4, 10, 110, 30], [10, 10, 110, 30])).toBe(false)
    expect(isBorderOf([13, 10, 110, 30], [10, 10, 110, 30])).toBe(false)
    expect(isBorderOf([0, 0, 300, 300], [10, 10, 110, 30])).toBe(false)
  })
  it('le chiavi distinguono righe, tracciati e contenuto', () => {
    expect(runKey(2, 7)).toBe('r:2:7')
    expect(pathKey(2, 7)).toBe('p:2:7')
    expect(isContentKey('r:2:7') && isContentKey('p:1:0')).toBe(true)
    expect(isContentKey('f:12_0:0') || isContentKey('i:abc')).toBe(false)
  })
})

describe('spostamenti del contenuto nella richiesta', () => {
  const BASE = [{ w: 595, h: 842 }, { w: 595, h: 842 }]
  const h: HistoryOp[] = [
    { kind: 'content', move: { target: 'run', page: 1, index: 3, dx: 5, dy: -10 } },
    { kind: 'content', move: { target: 'path', page: 1, index: 0, dx: 0, dy: -20 } },
    { kind: 'text', page: 1, run: 4, text: 'nuovo' },
    { kind: 'content', move: { target: 'run', page: 1, index: 4, dx: 1, dy: 1 } },
    { kind: 'content', move: { target: 'run', page: 2, index: 0, dx: 9, dy: 9 } },
    { kind: 'content', move: { target: 'run', page: 2, index: 0, dx: 0, dy: 0 } }
  ]
  const original = (_p: number, r: number) => `orig${r}`
  it('uno spostamento è assoluto: l\'ultimo vince e quello a zero lo annulla', () => {
    const m = reduceContentOffsets(h, h.length)
    expect([...m.keys()].sort()).toEqual(['p:1:0', 'r:1:3', 'r:1:4'])
    expect(m.get('r:1:3')).toMatchObject({ dx: 5, dy: -10 })
  })
  it('una riga spostata entra tra le modifiche con il suo testo, i tracciati in contentMoves', () => {
    const req = toExportRequest(h, h.length, BASE, original)
    expect(req.contentMoves).toEqual([{ page: 1, index: 0, dx: 0, dy: -20 }])
    expect(req.textEdits).toContainEqual({ page: 1, run: 3, text: 'orig3', dx: 5, dy: -10 })
    expect(req.textEdits).toContainEqual({ page: 1, run: 4, text: 'nuovo', fitTo: undefined, dx: 1, dy: 1 })
  })
  it('gli spostamenti sulle pagine eliminate spariscono', () => {
    const del: HistoryOp[] = [...h, { kind: 'pages', op: { type: 'delete', key: 1 } }]
    const req = toExportRequest(del, del.length, BASE, original)
    expect(req.contentMoves).toEqual([])
    expect(req.textEdits).toEqual([])
  })
  it('un progetto salvato ripristina gli spostamenti', () => {
    const req = toExportRequest(h, h.length, BASE, original)
    const back = historyFromRequest(req)
    expect(toExportRequest(back, back.length, BASE, original)).toEqual(req)
    expect(reduceContentOffsets(back, back.length).size).toBe(3)
  })
})

describe('eliminazione del contenuto originale', () => {
  const BASE = [{ w: 595, h: 842 }]
  const original = (_p: number, r: number) => `orig${r}`
  const h: HistoryOp[] = [
    { kind: 'text', page: 1, run: 2, text: 'cambiato' },
    { kind: 'content', move: { target: 'run', page: 1, index: 2, dx: 4, dy: 4 } },
    { kind: 'content', move: { target: 'path', page: 1, index: 5, dx: 4, dy: 4 } },
    { kind: 'contentDelete', target: 'run', page: 1, index: 2 },
    { kind: 'contentDelete', target: 'path', page: 1, index: 5 },
    { kind: 'contentDelete', target: 'path', page: 1, index: 9 }
  ]
  it('le chiavi eliminate sono quelle della cronologia', () => {
    expect([...reduceContentDeleted(h, h.length)].sort()).toEqual(['p:1:5', 'p:1:9', 'r:1:2'])
    expect(reduceContentDeleted(h, 3).size).toBe(0)
  })
  it('un elemento eliminato non viene anche modificato o spostato', () => {
    const req = toExportRequest(h, h.length, BASE, original)
    expect(req.textEdits).toEqual([{ page: 1, run: 2, text: '', delete: true }])
    expect(req.contentMoves).toEqual([
      { page: 1, index: 5, dx: 0, dy: 0, delete: true },
      { page: 1, index: 9, dx: 0, dy: 0, delete: true }
    ])
  })
  it('il progetto salvato ricostruisce le eliminazioni', () => {
    const req = toExportRequest(h, h.length, BASE, original)
    const back = historyFromRequest(req)
    expect(toExportRequest(back, back.length, BASE, original)).toEqual(req)
  })
})
