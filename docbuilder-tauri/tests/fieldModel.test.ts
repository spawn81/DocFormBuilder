import { describe, expect, it } from 'vitest'
import type { Field, HistoryOp, NewField } from '../shared/types/doc'
import { defaultHeaderFooter, historyFromRequest, reduceExtraPages, reduceFields, reduceHeaderFooter, reduceItems, reduceTextEdits, toExportRequest, uniqueName, validateFieldName } from '../app/utils/fieldModel'

const base: Field[] = [{
  id: '10_0', name: 'P1.nome', kind: 'text', value: null, flags: 0, maxLen: null, options: [], fontSize: 0, quadding: 0,
  readOnly: false, required: false, tooltip: null, background: null, border: null,
  widgets: [{ id: '10_0', page: 1, rect: [10, 10, 110, 30], exportValue: null }]
}]

const nf: NewField = { id: 'n1', name: 'nuovo', kind: 'checkbox', widgets: [{ page: 2, rect: [0, 0, 12, 12] }], props: { border: [0, 0, 0] } }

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
    const req = toExportRequest(h, 3, (p, r) => (p === 2 && r === 0 ? 'orig' : 'altro'))
    expect(req.textEdits).toEqual([{ page: 1, run: 3, text: 'due' }])
  })
  it('l\'esportazione conserva l\'ordine delle operazioni sui campi', () => {
    const ops: HistoryOp[] = [
      { kind: 'field', op: { type: 'add', field: nf } },
      { kind: 'text', page: 1, run: 0, text: 'x' },
      { kind: 'field', op: { type: 'delete', id: 'n1' } }
    ]
    expect(toExportRequest(ops, 3, () => '').fieldOps.map(o => o.type)).toEqual(['add', 'delete'])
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
    expect(reduceExtraPages(h, 2)).toEqual([])
    expect(reduceExtraPages(h, 3)).toEqual([{ width: 400, height: 300 }])
    expect(reduceHeaderFooter(h, 3)).toBeNull()
    expect(reduceHeaderFooter(h, 4)?.footer.center).toBe('{page} / {pages}')
  })
  it('la richiesta contiene tutto e il progetto si ricostruisce da essa', () => {
    const req = toExportRequest(h, 4, () => undefined)
    expect(req.items).toHaveLength(1)
    expect(req.extraPages).toHaveLength(1)
    expect(req.headerFooter).not.toBeNull()
    const back = historyFromRequest(req)
    expect(toExportRequest(back, back.length, () => undefined)).toEqual(req)
  })
})
