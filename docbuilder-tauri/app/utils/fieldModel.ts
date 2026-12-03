import type { MessageKey } from '~/locales/it'
import { t } from '~/utils/i18n'
import type { ContentItem, ContentMove, ExportRequest, Field, FieldOp, FieldPatch, FieldValue, HeaderFooter, ContentOffset, HistoryOp, NewField, PageSpec, Rect, Rgb, TextEdit } from '#shared/types/doc'

const rgb = (a: number[] | undefined): Rgb | null => (a && a.length >= 3 ? [a[0]!, a[1]!, a[2]!] : a && a.length === 1 ? [a[0]!, a[0]!, a[0]!] : null)

export function fieldFromNew(nf: NewField): Field {
  const p = nf.props
  return {
    id: nf.id,
    name: nf.name,
    kind: nf.kind,
    value: p.value ?? (nf.kind === 'checkbox' ? false : null),
    flags: 0,
    maxLen: p.maxLen ?? (nf.kind === 'comb' ? 10 : null),
    options: p.options ?? [],
    fontSize: p.fontSize ?? 0,
    quadding: p.quadding ?? 0,
    readOnly: p.readOnly ?? false,
    required: p.required ?? false,
    tooltip: p.tooltip || null,
    background: rgb(p.background),
    border: rgb(p.border),
    widgets: nf.widgets.map((w, i) => ({ id: `${nf.id}:${i}`, page: w.page, rect: [...w.rect] as Rect, exportValue: w.exportValue ?? (nf.kind === 'radio' ? `Choice${i + 1}` : null) }))
  }
}

export function applyPatch(f: Field, p: FieldPatch) {
  if (p.name !== undefined) f.name = p.name
  if (p.maxLen !== undefined) f.maxLen = p.maxLen
  if (p.readOnly !== undefined) f.readOnly = p.readOnly
  if (p.required !== undefined) f.required = p.required
  if (p.fontSize !== undefined) f.fontSize = p.fontSize
  if (p.quadding !== undefined) f.quadding = p.quadding
  if (p.options !== undefined) f.options = p.options.map(o => ({ ...o }))
  if (p.tooltip !== undefined) f.tooltip = p.tooltip || null
  if (p.background !== undefined) f.background = rgb(p.background)
  if (p.border !== undefined) f.border = rgb(p.border)
  if (p.value !== undefined) f.value = p.value
}

/** Applica un'operazione allo stato dei campi (stessa semantica del lato Rust). */
export function applyFieldOp(fields: Map<string, Field>, op: FieldOp) {
  switch (op.type) {
    case 'add':
      fields.set(op.field.id, fieldFromNew(op.field))
      break
    case 'update': {
      const f = fields.get(op.id)
      if (f) applyPatch(f, op.patch)
      break
    }
    case 'value': {
      const f = fields.get(op.id)
      if (f) f.value = op.value
      break
    }
    case 'move': {
      const w = fields.get(op.id)?.widgets[op.widget ?? 0]
      if (w) w.rect = [Math.min(op.rect[0], op.rect[2]), Math.min(op.rect[1], op.rect[3]), Math.max(op.rect[0], op.rect[2]), Math.max(op.rect[1], op.rect[3])]
      break
    }
    case 'delete':
      fields.delete(op.id)
      break
  }
}

export function cloneFields(list: Field[]): Map<string, Field> {
  return new Map(list.map(f => [f.id, structuredClone(f)]))
}

/** Stato effettivo dei campi dopo le prime `count` voci della cronologia. */
export function reduceFields(base: Field[], history: HistoryOp[], count: number): Map<string, Field> {
  const m = cloneFields(base)
  for (const h of history.slice(0, count)) if (h.kind === 'field') applyFieldOp(m, h.op)
  return m
}

export function reduceTextEdits(history: HistoryOp[], count: number): Map<string, TextEdit> {
  const m = new Map<string, TextEdit>()
  for (const h of history.slice(0, count)) if (h.kind === 'text') m.set(`${h.page}:${h.run}`, { page: h.page, run: h.run, text: h.text, fitTo: h.fitTo, ...(h.styles?.length ? { styles: h.styles } : {}) })
  return m
}

/** Elementi disegnati (testo libero, linee, rettangoli) dopo le prime `count` voci della cronologia. */
export function reduceItems(history: HistoryOp[], count: number): ContentItem[] {
  const m = new Map<string, ContentItem>()
  for (const h of history.slice(0, count)) {
    if (h.kind === 'pages' && h.op.type === 'duplicate') {
      // la copia di una pagina porta con sé una copia dei suoi elementi
      const { key, newKey } = h.op
      for (const i of [...m.values()]) if (i.page === key) m.set(`${i.id}@${newKey}`, { ...structuredClone(i), id: `${i.id}@${newKey}`, page: newKey })
    }
    if (h.kind !== 'item') continue
    const op = h.op
    if (op.type === 'add') m.set(op.item.id, structuredClone(op.item))
    else if (op.type === 'delete') m.delete(op.id)
    else {
      const cur = m.get(op.id)
      if (cur) m.set(op.id, { ...cur, ...op.patch } as ContentItem)
    }
  }
  return [...m.values()]
}
export function reduceHeaderFooter(history: HistoryOp[], count: number): HeaderFooter | null {
  let value: HeaderFooter | null = null
  for (const h of history.slice(0, count)) if (h.kind === 'headerFooter') value = h.value
  return value
}

/** Elenco delle pagine dopo le prime `count` voci della cronologia, con la prossima chiave libera. */
export function reducePageState(history: HistoryOp[], count: number, base: { w: number, h: number }[]): { pages: PageSpec[], nextKey: number } {
  let pages: PageSpec[] = base.map((s, i) => ({ key: i + 1, source: i + 1, width: s.w, height: s.h }))
  let maxKey = base.length
  for (const h of history.slice(0, count)) {
    if (h.kind === 'page') {
      pages.push({ key: ++maxKey, source: null, width: h.size.width, height: h.size.height })
    } else if (h.kind === 'pages') {
      const op = h.op
      const idx = op.type === 'set' ? -1 : pages.findIndex(p => p.key === op.key)
      if (op.type === 'set') {
        pages = op.pages.map(p => ({ ...p }))
        maxKey = Math.max(maxKey, ...pages.map(p => p.key))
      } else if (idx < 0) {
        continue
      } else if (op.type === 'delete') {
        if (pages.length > 1) pages.splice(idx, 1)
      } else if (op.type === 'duplicate') {
        const src = pages[idx]!
        pages.splice(idx + 1, 0, { key: op.newKey, source: src.source, width: src.width, height: src.height })
        maxKey = Math.max(maxKey, op.newKey)
      } else {
        const [p] = pages.splice(idx, 1)
        pages.splice(Math.min(Math.max(0, op.to), pages.length), 0, p!)
      }
    }
  }
  return { pages, nextKey: maxKey + 1 }
}
export const reducePages = (history: HistoryOp[], count: number, base: { w: number, h: number }[]) => reducePageState(history, count, base).pages
export const contentKey = (target: 'run' | 'path', page: number, index: number) => `${target === 'run' ? 'r' : 'p'}:${page}:${index}`
/** Spostamenti totali di righe di testo e tracciati dopo le prime `count` voci della cronologia. */
export function reduceContentOffsets(history: HistoryOp[], count: number): Map<string, ContentOffset> {
  const m = new Map<string, ContentOffset>()
  for (const h of history.slice(0, count)) {
    if (h.kind !== 'content') continue
    const k = contentKey(h.move.target, h.move.page, h.move.index)
    if (h.move.dx || h.move.dy) m.set(k, h.move)
    else m.delete(k)
  }
  return m
}
/** Chiavi dei tracciati, delle immagini e delle righe originali eliminate. */
export function reduceContentDeleted(history: HistoryOp[], count: number): Set<string> {
  const s = new Set<string>()
  for (const h of history.slice(0, count)) if (h.kind === 'contentDelete') s.add(contentKey(h.target, h.page, h.index))
  return s
}
/** Richiesta da inviare al motore (anteprima ed esportazione). Le modifiche di testo che tornano all'originale vengono scartate. */
export function toExportRequest(history: HistoryOp[], count: number, base: { w: number, h: number }[], original: (page: number, run: number) => string | undefined): ExportRequest {
  const pages = reducePages(history, count, base)
  const keys = new Set(pages.map(p => p.key))
  const textEdits = [...reduceTextEdits(history, count).values()].filter(e => keys.has(e.page) && (original(e.page, e.run) !== e.text || !!e.styles?.length))
  const contentMoves: ContentMove[] = []
  const deleted = reduceContentDeleted(history, count)
  for (const k of deleted) {
    const [t, page, index] = k.split(':')
    if (!keys.has(Number(page))) continue
    if (t === 'p') {
      contentMoves.push({ page: Number(page), index: Number(index), dx: 0, dy: 0, delete: true })
    } else {
      const i = textEdits.findIndex(e => e.page === Number(page) && e.run === Number(index))
      if (i >= 0) textEdits.splice(i, 1)
      textEdits.push({ page: Number(page), run: Number(index), text: '', delete: true })
    }
  }
  for (const o of reduceContentOffsets(history, count).values()) {
    if (!keys.has(o.page) || deleted.has(contentKey(o.target, o.page, o.index))) continue
    if (o.target === 'path') {
      contentMoves.push({ page: o.page, index: o.index, dx: o.dx, dy: o.dy })
      continue
    }
    // una riga spostata viaggia nella lista delle modifiche di testo, con il testo che ha
    const edit = textEdits.find(e => e.page === o.page && e.run === o.index)
    if (edit) {
      edit.dx = o.dx
      edit.dy = o.dy
    } else {
      const text = original(o.page, o.index)
      if (text !== undefined) textEdits.push({ page: o.page, run: o.index, text, dx: o.dx, dy: o.dy })
    }
  }
  const fieldOps = history.slice(0, count).flatMap(h => (h.kind === 'field' ? [h.op] : []))
  return {
    textEdits,
    fieldOps,
    extraPages: [],
    pages,
    items: reduceItems(history, count).filter(i => keys.has(i.page)),
    contentMoves,
    headerFooter: reduceHeaderFooter(history, count)
  }
}

/** Cronologia equivalente a una richiesta salvata in un progetto. */
export function historyFromRequest(r: ExportRequest): HistoryOp[] {
  return [
    ...(r.pages?.length ? [{ kind: 'pages', op: { type: 'set', pages: r.pages } } as HistoryOp] : (r.extraPages ?? []).map(size => ({ kind: 'page', size }) as HistoryOp)),
    ...(r.fieldOps ?? []).map(op => ({ kind: 'field', op }) as HistoryOp),
    ...(r.items ?? []).map(item => ({ kind: 'item', op: { type: 'add', item } }) as HistoryOp),
    ...(r.headerFooter ? [{ kind: 'headerFooter', value: r.headerFooter } as HistoryOp] : []),
    ...(r.textEdits ?? []).filter(t => !t.delete).map(t => ({ kind: 'text', page: t.page, run: t.run, text: t.text, fitTo: t.fitTo, styles: t.styles }) as HistoryOp),
    ...(r.textEdits ?? []).filter(t => t.delete).map(t => ({ kind: 'contentDelete', target: 'run', page: t.page, index: t.run }) as HistoryOp),
    ...(r.contentMoves ?? []).filter(m => m.delete).map(m => ({ kind: 'contentDelete', target: 'path', page: m.page, index: m.index }) as HistoryOp),
    ...(r.textEdits ?? []).filter(t => t.dx || t.dy).map(t => ({ kind: 'content', move: { target: 'run', page: t.page, index: t.run, dx: t.dx ?? 0, dy: t.dy ?? 0 } }) as HistoryOp),
    ...(r.contentMoves ?? []).filter(m => !m.delete).map(m => ({ kind: 'content', move: { target: 'path', page: m.page, index: m.index, dx: m.dx, dy: m.dy } }) as HistoryOp)
  ]
}

export function defaultHeaderFooter(): HeaderFooter {
  return {
    header: { left: '', center: '', right: '' },
    footer: { left: '', center: '{page} / {pages}', right: '' },
    title: '',
    family: 'sans',
    size: 9,
    color: [0.35, 0.35, 0.35],
    marginY: 28,
    marginX: 40,
    rule: true,
    skipFirst: false,
    firstNumber: 1
  }
}

/** Nome libero con suffisso progressivo. */
export function uniqueName(base: string, taken: Iterable<string>): string {
  const set = new Set(taken)
  if (!set.has(base)) return base
  const m = /^(.*?)(?:_(\d+))?$/.exec(base)!
  const stem = m[1]!
  for (let i = Number(m[2] ?? 1) + 1; ; i++) {
    const c = `${stem}_${i}`
    if (!set.has(c)) return c
  }
}

export function validateFieldName(name: string, taken: Iterable<string>, currentName?: string): string | null {
  const n = name.trim()
  if (!n) return t('name.required')
  if (n.split('.').some(p => !p.trim())) return t('name.empty_part')
  if (n !== currentName && new Set(taken).has(n)) return t('name.duplicate')
  return null
}

/** Nome leggibile del tipo di campo. */
export const kindLabel = (kind: string) => t(`kind.${kind}` as MessageKey)

export const kindIcons: Record<string, string> = {
  text: 'i-lucide-text-cursor-input',
  multiline: 'i-lucide-align-left',
  comb: 'i-lucide-grid-3x3',
  checkbox: 'i-lucide-square-check',
  radio: 'i-lucide-circle-dot',
  combo: 'i-lucide-chevron-down-square',
  list: 'i-lucide-list',
  button: 'i-lucide-mouse-pointer-click',
  signature: 'i-lucide-signature',
  unknown: 'i-lucide-shapes'
}

/** Valore da mostrare come testo di un campo. */
export function valueText(v: FieldValue | null | undefined): string {
  if (v === null || v === undefined) return ''
  if (typeof v === 'boolean') return v ? t('unit.yes') : ''
  return Array.isArray(v) ? v.join(', ') : v
}
