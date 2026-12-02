export type FieldKind = 'text' | 'multiline' | 'comb' | 'checkbox' | 'radio' | 'combo' | 'list' | 'button' | 'signature' | 'unknown'

/** [x1, y1, x2, y2] in punti PDF, origine in basso a sinistra */
export type Rect = [number, number, number, number]
export type Rgb = [number, number, number]
export type FieldValue = string | boolean | string[]

export interface Widget {
  id: string
  page: number
  rect: Rect
  exportValue?: string | null
}

export interface FieldOption {
  value: string
  label: string
}

export interface Field {
  id: string
  name: string
  kind: FieldKind
  value: FieldValue | null
  flags: number
  maxLen: number | null
  options: FieldOption[]
  fontSize: number
  quadding: number
  readOnly: boolean
  required: boolean
  tooltip: string | null
  background: Rgb | null
  border: Rgb | null
  widgets: Widget[]
}

export interface TextRun {
  index: number
  text: string
  font: string
  baseFont: string
  size: number
  x: number
  y: number
  width: number
  fragments: number
}

export interface DocInfo {
  path: string
  name: string
  pages: number
  fields: Field[]
  hasXfa: boolean
}

export interface FieldPatch {
  name?: string
  value?: FieldValue
  maxLen?: number
  readOnly?: boolean
  required?: boolean
  fontSize?: number
  quadding?: number
  options?: FieldOption[]
  tooltip?: string
  /** array vuoto = nessuno sfondo */
  background?: number[]
  border?: number[]
}

export interface NewWidget {
  page: number
  rect: Rect
  exportValue?: string | null
}

export interface NewField {
  id: string
  name: string
  kind: FieldKind
  widgets: NewWidget[]
  props: FieldPatch
}

export type FieldOp
  = | { type: 'add', field: NewField }
    | { type: 'update', id: string, patch: FieldPatch }
    | { type: 'move', id: string, widget?: number, rect: Rect, border?: boolean }
    | { type: 'delete', id: string, border?: boolean }
    | { type: 'value', id: string, value: FieldValue }

export interface TextEdit {
  page: number
  run: number
  text: string
  /** larghezza disponibile in punti: il testo più largo viene stretto per entrarci */
  fitTo?: number
}

export interface ExportRequest {
  textEdits: TextEdit[]
  fieldOps: FieldOp[]
}

export interface TextCheck {
  ok: boolean
  overflow: boolean
  usedFallback: boolean
  missing: string[]
  error: string | null
  oldWidth: number
  newWidth: number
  naturalWidth: number
  x: number
  collisions: Collision[]
  available: number | null
  fitPossible: boolean
  /** se il testo è stato stretto: [larghezza, corpo] come frazioni */
  fit: [number, number] | null
}

export interface Collision {
  kind: 'field' | 'text'
  id: string | null
  widget: number | null
  name: string | null
  rect: Rect
}

export interface ExportInfo {
  path: string
  size: number
  textResults: { oldWidth: number, newWidth: number, usedFallback: boolean }[]
}

/** Voce della cronologia: una modifica di testo o un'operazione sui campi */
export type HistoryOp
  = | { kind: 'text', page: number, run: number, text: string, fitTo?: number }
    | { kind: 'field', op: FieldOp }

export interface Project {
  version: number
  sourcePath: string
  edits: { textEdits: TextEdit[], fieldOps: FieldOp[] }
}
