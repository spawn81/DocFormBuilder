import { describe, expect, it } from 'vitest'
import type { Field, HistoryOp, NewField } from '../shared/types/doc'
import { defaultHeaderFooter, historyFromRequest, reduceFields, reduceHeaderFooter, reduceItems, reducePages, reducePageState, reduceTextEdits, toExportRequest, uniqueName, validateFieldName } from '../app/utils/fieldModel'

const base: Field[] = [{
  id: '10_0', name: 'P1.nome', kind: 'text', value: null, flags: 0, maxLen: null, options: [], fontSize: 0, quadding: 0,
  readOnly: false, required: false, tooltip: null, background: null, border: null,
  widgets: [{ id: '10_0', page: 1, rect: [10, 10, 110, 30], exportValue: null }]
}]

const nf: NewField = { id: 'n1', name: 'nuovo', kind: 'checkbox', widgets: [{ page: 2, rect: [0, 0, 12, 12] }], props: { border: [0, 0, 0] } }

const BASE = [{ w: 595, h: 842 }, { w: 595, h: 842 }]
describe('reduceFields', () => {
  it('applica valore, spostamento e aggiornamento senza toccare l\'originale', () => {
    const h: HistoryOp[] = [
      { kind: 'field', op: { type: 'value', id: '10_0', value: 'Mario' } },
      { kind: 'field', op: { type: 'move', id: '10_0', rect: [30, 40, 5, 6] } },
      { kind: 'field', op: { type: 'update', id: '10_0', patch: { required: true, background: [1, 1, 1], tooltip: 'x' } } }
    ]
    const f = reduceFields(base, h, 3).get('10_0')!
    expect(f.value).toBe('Mario')
    expect(f.widgets[0]!.rect).toEqual([5, 6, 30, 40])
    expect(f.required).toBe(true)
    expect(f.background).toEqual([1, 1, 1])
    expect(base[0]!.value).toBeNull()
    expect(base[0]!.widgets[0]!.rect).toEqual([10, 10, 110, 30])
  })

  it('annullare significa leggere meno voci della cronologia', () => {
    const h: HistoryOp[] = [
      { kind: 'field', op: { type: 'add', field: nf } },
      { kind: 'field', op: { type: 'value', id: 'n1', value: true } },
      { kind: 'field', op: { type: 'delete', id: '10_0' } }
    ]
    expect(reduceFields(base, h, 3).has('10_0')).toBe(false)
    expect(reduceFields(base, h, 2).get('n1')!.value).toBe(true)
    expect(reduceFields(base, h, 1).get('n1')!.value).toBe(false)
    expect(reduceFields(base, h, 0).has('n1')).toBe(false)
  })

  it('un colore vuoto rimuove lo sfondo', () => {
    const h: HistoryOp[] = [
      { kind: 'field', op: { type: 'update', id: '10_0', patch: { background: [0.5, 0.5, 0.5] } } },
      { kind: 'field', op: { type: 'update', id: '10_0', patch: { background: [] } } }
    ]
    expect(reduceFields(base, h, 2).get('10_0')!.background).toBeNull()
  })
})

describe('testo', () => {
  const h: HistoryOp[] = [
    { kind: 'text', page: 1, run: 3, text: 'uno' },
    { kind: 'text', page: 1, run: 3, text: 'due' },
    { kind: 'text', page: 2, run: 0, text: 'orig' }
  ]
  it('l\'ultima modifica per riga prevale', () => {
    expect(reduceTextEdits(h, 3).get('1:3')!.text).toBe('due')
    expect(reduceTextEdits(h, 1).get('1:3')!.text).toBe('uno')
  })
  it('le modifiche che tornano al testo originale non vengono esportate', () => {
    const req = toExportRequest(h, 3, BASE, (p, r) => (p === 2 && r === 0 ? 'orig' : 'altro'))
    expect(req.textEdits).toEqual([{ page: 1, run: 3, text: 'due' }])
  })
  it('l\'esportazione conserva l\'ordine delle operazioni sui campi', () => {
    const ops: HistoryOp[] = [
      { kind: 'field', op: { type: 'add', field: nf } },
      { kind: 'text', page: 1, run: 0, text: 'x' },
      { kind: 'field', op: { type: 'delete', id: 'n1' } }
    ]
    expect(toExportRequest(ops, 3, BASE, () => '').fieldOps.map(o => o.type)).toEqual(['add', 'delete'])
  })
})

describe('nomi', () => {
  it('uniqueName aggiunge un suffisso progressivo', () => {
    expect(uniqueName('testo', ['altro'])).toBe('testo')
    expect(uniqueName('testo', ['testo'])).toBe('testo_2')
    expect(uniqueName('testo', ['testo', 'testo_2'])).toBe('testo_3')
    expect(uniqueName('testo_2', ['testo_2'])).toBe('testo_3')
  })
  it('validateFieldName rifiuta vuoti, parti vuote e duplicati', () => {
    expect(validateFieldName('', [])).toBeTruthy()
    expect(validateFieldName('a..b', [])).toBeTruthy()
    expect(validateFieldName('a', ['a'])).toBeTruthy()
    expect(validateFieldName('a', ['a'], 'a')).toBeNull()
    expect(validateFieldName('P1.a', ['b'])).toBeNull()
  })
})

describe('elementi, intestazione e pagine', () => {
  const item = { type: 'text', id: 'i1', page: 1, rect: [10, 100, 110, 60], text: 'Ciao', family: 'sans', bold: false, italic: false, size: 12, color: [0, 0, 0], align: 0 } as const
  const h: HistoryOp[] = [
    { kind: 'item', op: { type: 'add', item } },
    { kind: 'item', op: { type: 'update', id: 'i1', patch: { text: 'Salve', bold: true } } },
    { kind: 'page', size: { width: 400, height: 300 } },
    { kind: 'headerFooter', value: defaultHeaderFooter() },
    { kind: 'item', op: { type: 'delete', id: 'i1' } }
  ]
  it('applica aggiunte, modifiche ed eliminazioni degli elementi', () => {
    expect(reduceItems(h, 1)).toHaveLength(1)
    const [i] = reduceItems(h, 2)
    expect(i).toMatchObject({ text: 'Salve', bold: true, size: 12 })
    expect(reduceItems(h, 5)).toHaveLength(0)
  })
  it('non modifica gli oggetti della cronologia', () => {
    reduceItems(h, 2)
    expect((h[0] as { op: { item: { text: string } } }).op.item.text).toBe('Ciao')
  })
  it('pagine e intestazione seguono l\'annulla', () => {
    expect(reducePages(h, 2, BASE)).toHaveLength(2)
    expect(reducePages(h, 3, BASE).at(-1)).toEqual({ key: 3, source: null, width: 400, height: 300 })
    expect(reduceHeaderFooter(h, 3)).toBeNull()
    expect(reduceHeaderFooter(h, 4)?.footer.center).toBe('{page} / {pages}')
  })
  it('la richiesta contiene tutto e il progetto si ricostruisce da essa', () => {
    const req = toExportRequest(h, 4, BASE, () => undefined)
    expect(req.items).toHaveLength(1)
    expect(req.pages).toHaveLength(3)
    expect(req.headerFooter).not.toBeNull()
    const back = historyFromRequest(req)
    expect(toExportRequest(back, back.length, BASE, () => undefined)).toEqual(req)
  })
})
describe('gestione delle pagine', () => {
  const text = (id: string, page: number) => ({ type: 'text', id, page, rect: [10, 100, 110, 60], text: id, family: 'sans', bold: false, italic: false, size: 12, color: [0, 0, 0], align: 0 }) as const
  const keys = (h: HistoryOp[]) => reducePages(h, h.length, BASE).map(p => p.key)
  it('elimina, sposta e duplica mantenendo le chiavi', () => {
    const h: HistoryOp[] = [
      { kind: 'pages', op: { type: 'duplicate', key: 1, newKey: 3 } },
      { kind: 'pages', op: { type: 'move', key: 2, to: 0 } },
      { kind: 'pages', op: { type: 'delete', key: 1 } }
    ]
    expect(keys(h.slice(0, 1))).toEqual([1, 3, 2])
    expect(keys(h.slice(0, 2))).toEqual([2, 1, 3])
    expect(keys(h)).toEqual([2, 3])
    expect(reducePageState(h, 3, BASE).nextKey).toBe(4)
  })
  it('una pagina duplicata ha l\'origine della pagina copiata, anche se è a sua volta una copia', () => {
    const h: HistoryOp[] = [
      { kind: 'pages', op: { type: 'duplicate', key: 2, newKey: 3 } },
      { kind: 'pages', op: { type: 'duplicate', key: 3, newKey: 4 } },
      { kind: 'page', size: { width: 100, height: 100 } },
      { kind: 'pages', op: { type: 'duplicate', key: 5, newKey: 6 } }
    ]
    const p = reducePages(h, h.length, BASE)
    expect(p.map(x => [x.key, x.source])).toEqual([[1, 1], [2, 2], [3, 2], [4, 2], [5, null], [6, null]])
  })
  it('non elimina l\'ultima pagina e ignora chiavi sconosciute', () => {
    const h: HistoryOp[] = [
      { kind: 'pages', op: { type: 'delete', key: 1 } },
      { kind: 'pages', op: { type: 'delete', key: 2 } },
      { kind: 'pages', op: { type: 'delete', key: 99 } }
    ]
    expect(keys(h)).toEqual([2])
  })
  it('gli elementi seguono la pagina e la copia ha i suoi', () => {
    const h: HistoryOp[] = [
      { kind: 'item', op: { type: 'add', item: text('a', 1) } },
      { kind: 'pages', op: { type: 'duplicate', key: 1, newKey: 3 } },
      { kind: 'item', op: { type: 'update', id: 'a@3', patch: { text: 'copia' } } }
    ]
    const items = reduceItems(h, h.length)
    expect(items.map(i => [i.id, i.page])).toEqual([['a', 1], ['a@3', 3]])
    expect(items[0]).toMatchObject({ text: 'a' })
    expect(items[1]).toMatchObject({ text: 'copia' })
  })
  it('la richiesta scarta testi ed elementi delle pagine eliminate', () => {
    const h: HistoryOp[] = [
      { kind: 'item', op: { type: 'add', item: text('a', 1) } },
      { kind: 'item', op: { type: 'add', item: text('b', 2) } },
      { kind: 'text', page: 2, run: 0, text: 'x' },
      { kind: 'pages', op: { type: 'delete', key: 2 } }
    ]
    const req = toExportRequest(h, h.length, BASE, () => 'orig')
    expect(req.items.map(i => i.id)).toEqual(['a'])
    expect(req.textEdits).toEqual([])
    expect(req.pages.map(p => p.key)).toEqual([1])
  })
  it('un progetto salvato ripristina l\'elenco delle pagine', () => {
    const h: HistoryOp[] = [
      { kind: 'pages', op: { type: 'duplicate', key: 1, newKey: 3 } },
      { kind: 'pages', op: { type: 'move', key: 3, to: 2 } },
      { kind: 'item', op: { type: 'add', item: text('a', 3) } }
    ]
    const req = toExportRequest(h, h.length, BASE, () => undefined)
    const back = historyFromRequest(req)
    expect(toExportRequest(back, back.length, BASE, () => undefined)).toEqual(req)
    expect(reducePages(back, back.length, BASE).map(p => p.key)).toEqual([1, 2, 3])
  })
})
