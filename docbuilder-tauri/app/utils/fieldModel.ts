import type { Field, FieldOp, FieldPatch, FieldValue, HistoryOp, NewField, Rect, Rgb, TextEdit } from '#shared/types/doc'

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
  for (const h of history.slice(0, count)) if (h.kind === 'text') m.set(`${h.page}:${h.run}`, { page: h.page, run: h.run, text: h.text })
  return m
}

/** Operazioni da inviare all'esportazione. Le modifiche di testo che tornano al testo originale vengono scartate. */
export function toExportRequest(history: HistoryOp[], count: number, original: (page: number, run: number) => string | undefined) {
  const textEdits = [...reduceTextEdits(history, count).values()].filter(e => original(e.page, e.run) !== e.text)
  const fieldOps = history.slice(0, count).flatMap(h => (h.kind === 'field' ? [h.op] : []))
  return { textEdits, fieldOps }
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
  if (!n) return 'Il nome è obbligatorio.'
  if (n.split('.').some(p => !p.trim())) return 'Il nome non può avere parti vuote tra i punti.'
  if (n !== currentName && new Set(taken).has(n)) return 'Esiste già un campo con questo nome.'
  return null
}

export const kindLabels: Record<string, string> = {
  text: 'Testo',
  multiline: 'Testo multilinea',
  comb: 'Caselle',
  checkbox: 'Casella di controllo',
  radio: 'Scelta singola',
  combo: 'Menu a tendina',
  list: 'Elenco',
  button: 'Pulsante',
  signature: 'Firma',
  unknown: 'Altro'
}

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
  if (typeof v === 'boolean') return v ? 'Sì' : ''
  return Array.isArray(v) ? v.join(', ') : v
}
