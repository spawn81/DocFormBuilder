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
  /** colore del testo (RGB da 0 a 1), se è un colore semplice */
  color?: [number, number, number] | null
  /** solo simboli (caselle, punti elenco): si spostano ed eliminano, non si riscrivono */
  symbol?: boolean
}

export interface DocInfo {
  path: string
  name: string
  pages: number
  fields: Field[]
  hasXfa: boolean
  /** riquadri a quattro linee sostituiti da un rettangolo all'apertura */
  mergedBorders: number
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
  /** spostamento della riga nella pagina, in punti (x a destra, y verso l'alto) */
  dx?: number
  dy?: number
  /** elimina la riga dalla pagina */
  delete?: boolean
  /** stili di parti del nuovo testo */
  styles?: StyleSpan[]
}

/** Stile di un tratto di testo: ciò che manca resta quello della riga originale */
export interface StyleAttrs {
  bold?: boolean
  italic?: boolean
  /** moltiplicatore del corpo originale */
  scale?: number
  color?: [number, number, number]
}

/** Stile dei caratteri `[start, end)` del nuovo testo */
export interface StyleSpan extends StyleAttrs {
  start: number
  end: number
}

/** Tracciato (rettangolo, linea o figura) della pagina originale che si può selezionare e spostare */
export interface ContentPath {
  index: number
  rect: Rect
  filled: boolean
  stroked: boolean
  kind: 'rect' | 'line' | 'path' | 'image'
}

/** Spostamento totale di un tracciato della pagina originale, in punti */
export interface ContentMove {
  page: number
  index: number
  dx: number
  dy: number
  /** elimina l'elemento invece di spostarlo */
  delete?: boolean
}

export interface PageSize {
  width: number
  height: number
}

export type Family = 'sans' | 'serif'

export interface TextItem {
  type: 'text'
  id: string
  page: number
  /** [x1, y1, x2, y2]: il testo parte dall'angolo in alto a sinistra e va a capo alla larghezza del riquadro */
  rect: Rect
  text: string
  family: Family
  bold: boolean
  italic: boolean
  size: number
  color: Rgb
  /** 0 sinistra, 1 centro, 2 destra */
  align: number
}

export interface LineItem {
  type: 'line'
  id: string
  page: number
  x1: number
  y1: number
  x2: number
  y2: number
  width: number
  color: Rgb
  dashed: boolean
}

export interface RectItem {
  type: 'rect'
  id: string
  page: number
  rect: Rect
  width: number
  stroke: Rgb | null
  fill: Rgb | null
}

export type ContentItem = TextItem | LineItem | RectItem

export interface Slots {
  left: string
  center: string
  right: string
}

/** Segnaposto nei testi: {page}, {pages}, {date}, {title} */
export interface HeaderFooter {
  header: Slots
  footer: Slots
  title: string
  family: Family
  size: number
  color: Rgb
  marginY: number
  marginX: number
  rule: boolean
  skipFirst: boolean
  firstNumber: number
}

/** Pagina del documento finale. Le pagine del file originale hanno come chiave il loro numero. */
export interface PageSpec {
  key: number
  /** pagina originale da cui copiare il contenuto; null per una pagina bianca */
  source: number | null
  width: number
  height: number
}
export type PageOp
  = | { type: 'delete', key: number }
    | { type: 'duplicate', key: number, newKey: number }
    /** `to` è l'indice (da 0) nell'elenco dopo lo spostamento */
    | { type: 'move', key: number, to: number }
    | { type: 'set', pages: PageSpec[] }
export interface ExportRequest {
  textEdits: TextEdit[]
  fieldOps: FieldOp[]
  extraPages: PageSize[]
  /** elenco finale delle pagine; `page` di testi, elementi e campi sono chiavi di questo elenco */
  pages: PageSpec[]
  items: ContentItem[]
  headerFooter: HeaderFooter | null
  /** tracciati spostati; le righe di testo spostate sono in `textEdits` (`dx`, `dy`) */
  contentMoves: ContentMove[]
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

/** Spostamento totale (non incrementale) di una riga di testo o di un tracciato della pagina originale */
export interface ContentOffset {
  target: 'run' | 'path'
  /** chiave della pagina */
  page: number
  /** indice della riga o del tracciato */
  index: number
  dx: number
  dy: number
}
/** Voce della cronologia: una modifica di testo o un'operazione sui campi */
type HistoryEntry
  = | { kind: 'text', page: number, run: number, text: string, fitTo?: number, styles?: StyleSpan[] }
    | { kind: 'item', op: ItemOp }
    | { kind: 'headerFooter', value: HeaderFooter | null }
    | { kind: 'page', size: PageSize }
    | { kind: 'pages', op: PageOp }
    | { kind: 'field', op: FieldOp }
    | { kind: 'content', move: ContentOffset }
    | { kind: 'contentDelete', target: 'run' | 'path', page: number, index: number }
/** `batch`: le voci con lo stesso numero sono un'unica azione per annulla e ripristina */
export type HistoryOp = HistoryEntry & { batch?: number }
export type ItemOp
  = | { type: 'add', item: ContentItem }
    | { type: 'update', id: string, patch: Partial<ContentItem> }
    | { type: 'delete', id: string }

export interface Project {
  version: number
  sourcePath: string
  /** presente se il progetto parte da un documento vuoto */
  blank?: { width: number, height: number, pages: number } | null
  edits: ExportRequest
}
