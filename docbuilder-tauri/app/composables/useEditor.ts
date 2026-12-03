import type { PDFDocumentProxy } from 'pdfjs-dist'
import type { ContentItem, ContentPath, DocInfo, Field, FieldKind, FieldOp, FieldPatch, FieldValue, HeaderFooter, HistoryOp, ItemOp, PageOp, PageSize, StyleSpan, Rect, TextCheck, TextRun } from '#shared/types/doc'
import { PX_PER_PT, clampRect, moveRect, normalize, round2, snap } from '~/utils/geometry'
import { clampGroupDelta, contains, intersects, isBorderOf, isContentKey, itemBounds, itemKey, itemMoved, pathKey, redoTarget, runBounds, runKey as contentRunKey, undoTarget, widgetKey } from '~/utils/selection'
import type { Obstacle } from '~/utils/textFit'
import { historyFromRequest, reduceContentDeleted, reduceContentOffsets, reduceFields, reduceHeaderFooter, reduceItems, reducePageState, reduceTextEdits, toExportRequest, uniqueName } from '~/utils/fieldModel'
import { planShift } from '~/utils/textFit'
import { loadPdfjs } from '~/utils/pdfjs'
import { errorMessage, useBackend } from './useBackend'

export type Tool = 'select' | 'text' | 'fill' | 'draw' | 'textbox' | 'line' | 'rect'
export type FitMode = 'custom' | 'width' | 'page'

export interface PlacedWidget {
  field: Field
  widgetIndex: number
}

const MAX_HISTORY = 5000

// ---- stato condiviso (l'app gira solo lato client)
const info = shallowRef<DocInfo | null>(null)
const pdf = shallowRef<PDFDocumentProxy | null>(null)
const baseSizes = shallowRef<{ w: number, h: number }[]>([])
const blankSpec = ref<{ width: number, height: number, pages: number } | null>(null)
const history = shallowRef<HistoryOp[]>([])
const cursor = ref(0)
const savedCursor = ref(0)
const runs = shallowRef(new Map<number, TextRun[]>())
const checks = shallowRef(new Map<string, TextCheck>())
const paths = shallowRef(new Map<number, ContentPath[]>())
const loading = ref(false)
const previewing = ref(false)
const tool = ref<Tool>('select')
const drawKind = ref<FieldKind>('text')
const zoom = ref(100)
const fit = ref<FitMode>('width')
const currentPage = ref(1)
const scrollRequest = ref({ page: 1, tick: 0 })
const selectedFieldId = ref<string | null>(null)
const selectedRun = ref<{ page: number, run: number } | null>(null)
const editingRun = ref<{ page: number, run: number } | null>(null)
const deleteBorder = ref(true)
const dialogs = reactive({ newDocument: false, headerFooter: false })
const clipboard = shallowRef<Field | null>(null)
/** Selezione multipla (due o più elementi): chiavi `f:<campo>:<widget>` e `i:<elemento>` */
const group = ref<Set<string>>(new Set())
/** Spostamento in corso della selezione multipla, in punti */
const groupDrag = ref<{ dx: number, dy: number } | null>(null)
let batchSeq = 0
const showFieldBoxes = ref(true)
const MERGE_KEY = 'docbuilder.mergeBorders'
const mergeBorders = ref(typeof localStorage === 'undefined' || localStorage.getItem(MERGE_KEY) !== '0')
watch(mergeBorders, v => localStorage.setItem(MERGE_KEY, v ? '1' : '0'))
const gridSize = ref(0)
const pageScaleNow = ref(PX_PER_PT)

const pageState = computed(() => reducePageState(history.value, cursor.value, baseSizes.value))
const pageList = computed(() => pageState.value.pages)
const pageSizes = computed(() => pageList.value.map(p => ({ w: p.width, h: p.height })))
const pageCount = computed(() => pageList.value.length)
const posByKey = computed(() => new Map(pageList.value.map((p, i) => [p.key, i + 1])))
/** Chiave stabile della pagina in questa posizione (da 1). */
const keyAt = (pos: number) => pageList.value[pos - 1]?.key ?? pos
/** Posizione (da 1) della pagina con questa chiave, o null se è stata eliminata. */
const posOf = (key: number) => posByKey.value.get(key) ?? null
/** Numero da mostrare per una chiave di pagina. */
const pageNumber = (key: number) => posByKey.value.get(key) ?? 0
const specOf = (key: number) => pageList.value.find(p => p.key === key)
const items = computed(() => reduceItems(history.value, cursor.value))
const headerFooter = computed(() => reduceHeaderFooter(history.value, cursor.value))
const selectedItemId = ref<string | null>(null)
const selectedItem = computed(() => items.value.find(i => i.id === selectedItemId.value) ?? null)
const itemsByPage = computed(() => {
  const m = new Map<number, ContentItem[]>()
  for (const i of items.value) {
    const pos = posByKey.value.get(i.page)
    if (pos) m.set(pos, [...(m.get(pos) ?? []), i])
  }
  return m
})
const fields = computed(() => (info.value ? reduceFields(info.value.fields, history.value, cursor.value) : new Map<string, Field>()))
const textEdits = computed(() => reduceTextEdits(history.value, cursor.value))
/** Spostamenti totali di righe di testo e tracciati originali, per chiave `r:<pagina>:<riga>` e `p:<pagina>:<tracciato>` */
const contentOffsets = computed(() => reduceContentOffsets(history.value, cursor.value))
/** Chiavi delle righe, dei tracciati e delle immagini originali eliminati */
const contentDeleted = computed(() => reduceContentDeleted(history.value, cursor.value))
const dirty = computed(() => cursor.value !== savedCursor.value)
const canUndo = computed(() => cursor.value > 0)
const canRedo = computed(() => cursor.value < history.value.length)

const widgetsByPage = computed(() => {
  const m = new Map<number, PlacedWidget[]>()
  for (const field of fields.value.values()) {
    field.widgets.forEach((w, widgetIndex) => {
      const pos = posByKey.value.get(w.page)
      if (!pos) return
      const list = m.get(pos) ?? []
      list.push({ field, widgetIndex })
      m.set(pos, list)
    })
  }
  return m
})

const selectedField = computed(() => (selectedFieldId.value ? fields.value.get(selectedFieldId.value) ?? null : null))

let loadingTask: { destroy: () => Promise<void> } | null = null
let toast: ReturnType<typeof useToast> | null = null
let coalesceKey: string | null = null
let checkTimers = new Map<string, ReturnType<typeof setTimeout>>()
let previewTimer: ReturnType<typeof setTimeout> | undefined
let previewToken = 0

function notify(title: string, description?: string, color: 'error' | 'success' | 'warning' | 'neutral' = 'neutral') {
  toast?.add({ title, description, color, duration: color === 'error' ? 8000 : 4000 })
}

function affectsPage(op: HistoryOp) {
  return op.kind !== 'field' || op.op.type === 'delete' || op.op.type === 'move'
}

function push(op: HistoryOp, key?: string) {
  const h = history.value.slice(0, cursor.value)
  if (key && key === coalesceKey && h.length > 0) {
    h[h.length - 1] = op
    if (savedCursor.value === h.length) savedCursor.value = -1
  } else {
    h.push(op)
    if (h.length > MAX_HISTORY) {
      h.shift()
      savedCursor.value -= 1
    }
  }
  coalesceKey = key ?? null
  history.value = h
  cursor.value = h.length
  if (affectsPage(op)) schedulePreview()
}

function pushField(op: FieldOp, key?: string) {
  push({ kind: 'field', op }, key)
}

/** Più voci che annulla e ripristina trattano come una sola. Con `key` uguale all'azione precedente la sostituisce. */
function pushBatch(ops: HistoryOp[], key?: string) {
  if (ops.length === 0) return
  if (ops.length === 1) {
    push(ops[0]!, key)
    return
  }
  const h = history.value.slice(0, cursor.value)
  const last = h.at(-1)
  if (key && key === coalesceKey && last?.batch !== undefined) {
    const b = last.batch
    while (h.length && h.at(-1)!.batch === b) h.pop()
    if (savedCursor.value > h.length) savedCursor.value = -1
  }
  const id = ++batchSeq
  for (const op of ops) h.push({ ...op, batch: id })
  while (h.length > MAX_HISTORY) {
    h.shift()
    savedCursor.value -= 1
  }
  coalesceKey = key ?? null
  history.value = h
  cursor.value = h.length
  if (ops.some(affectsPage)) schedulePreview()
}

function undo() {
  if (!canUndo.value) return
  cursor.value = undoTarget(history.value, cursor.value)
  coalesceKey = null
  revalidateSelection()
  schedulePreview()
}

function redo() {
  if (!canRedo.value) return
  cursor.value = redoTarget(history.value, cursor.value)
  coalesceKey = null
  revalidateSelection()
  schedulePreview()
}

function groupKeyExists(key: string) {
  const m = /^f:(.*):(\d+)$/.exec(key)
  if (m) {
    const w = fields.value.get(m[1]!)?.widgets[Number(m[2])]
    return !!w && posByKey.value.has(w.page)
  }
  if (isContentKey(key)) return posByKey.value.has(Number(key.split(':')[1])) && !contentDeleted.value.has(key)
  const it = items.value.find(i => itemKey(i.id) === key)
  return !!it && posByKey.value.has(it.page)
}

function revalidateSelection() {
  if (group.value.size) {
    const alive = new Set([...group.value].filter(groupKeyExists))
    if (alive.size !== group.value.size) setGroup(alive)
  }
  if (selectedFieldId.value && !fields.value.has(selectedFieldId.value)) selectedFieldId.value = null
  if (selectedItemId.value && !items.value.some(i => i.id === selectedItemId.value && posByKey.value.has(i.page))) selectedItemId.value = null
  const f = selectedFieldId.value ? fields.value.get(selectedFieldId.value) : null
  if (f && !f.widgets.some(w => posByKey.value.has(w.page))) selectedFieldId.value = null
  if (selectedRun.value && !posByKey.value.has(selectedRun.value.page)) selectedRun.value = null
  editingRun.value = null
  currentPage.value = Math.min(currentPage.value, pageCount.value || 1)
}

// ---- anteprima fedele: il PDF reale con le modifiche, generato dal motore
function schedulePreview() {
  clearTimeout(previewTimer)
  previewTimer = setTimeout(refreshPreview, 350)
}

async function refreshPreview() {
  if (!info.value) return
  const token = ++previewToken
  previewing.value = true
  try {
    const bytes = await useBackend().previewDocument(exportRequest())
    if (token !== previewToken) return
    const lib = await loadPdfjs()
    const task = lib.getDocument({ data: bytes, enableXfa: false })
    const doc = await task.promise
    if (token !== previewToken) {
      await task.destroy()
      return
    }
    const old = loadingTask
    loadingTask = task
    pdf.value = doc
    await old?.destroy()
  } catch (e) {
    if (token === previewToken) notify(t('msg.preview_failed'), errorMessage(e), 'error')
  } finally {
    if (token === previewToken) previewing.value = false
  }
}

// ---- documento
function resetState() {
  clearTimeout(previewTimer)
  previewToken++
  previewing.value = false
  history.value = []
  cursor.value = 0
  savedCursor.value = 0
  runs.value = new Map()
  paths.value = new Map()
  checks.value = new Map()
  selectedFieldId.value = null
  selectedRun.value = null
  selectedItemId.value = null
  currentPage.value = 1
  coalesceKey = null
  for (const t of checkTimers.values()) clearTimeout(t)
  checkTimers = new Map()
}

/** Carica un documento (aperto da file o creato) nella sessione di lavoro e nell'anteprima. */
async function load(getInfo: () => Promise<DocInfo>, blank: { width: number, height: number, pages: number } | null = null) {
  const backend = useBackend()
  loading.value = true
  try {
    const d = await getInfo()
    const bytes = await backend.documentBytes()
    const lib = await loadPdfjs()
    const task = lib.getDocument({ data: bytes, enableXfa: false })
    const doc = await task.promise
    const sizes: { w: number, h: number }[] = []
    for (let i = 1; i <= doc.numPages; i++) {
      const v = (await doc.getPage(i)).getViewport({ scale: 1 })
      sizes.push({ w: v.width, h: v.height })
    }
    await loadingTask?.destroy()
    loadingTask = task
    resetState()
    info.value = d
    pdf.value = doc
    baseSizes.value = sizes
    blankSpec.value = blank
    tool.value = 'select'
    if (d.mergedBorders > 0) notify(t('msg.borders_merged_title'), t('msg.borders_merged_text', { n: d.mergedBorders }), 'neutral')
    if (d.hasXfa) notify(t('msg.xfa_title'), t('msg.xfa_text'), 'warning')
    return true
  } catch (e) {
    notify(t('msg.open_failed'), errorMessage(e), 'error')
    return false
  } finally {
    loading.value = false
  }
}

const openFromPath = (path: string) => load(() => useBackend().openDocument(path, mergeBorders.value))

/** Crea un documento vuoto (dopo aver chiesto conferma se ci sono modifiche non salvate). */
async function newDocument(spec: { width: number, height: number, pages: number }) {
  if (!(await confirmDiscard())) return false
  return load(() => useBackend().newDocument(spec.width, spec.height, spec.pages), spec)
}

async function openDialog() {
  if (!(await confirmDiscard())) return
  const path = await useBackend().pickPdf()
  if (path) await openFromPath(path)
}

async function confirmDiscard() {
  if (!dirty.value) return true
  return useBackend().confirmDiscard(t('msg.discard'))
}

async function loadRuns(page: number) {
  if (runs.value.has(page)) return runs.value.get(page)!
  try {
    const source = specOf(page)?.source ?? null
    // una pagina bianca non ha testo da modificare
    const r = source === null ? [] : await useBackend().textRuns(source)
    const m = new Map(runs.value)
    m.set(page, r)
    runs.value = m
    return r
  } catch (e) {
    notify(t('msg.text_failed'), errorMessage(e), 'error')
    return []
  }
}

async function loadPaths(page: number) {
  if (paths.value.has(page)) return paths.value.get(page)!
  try {
    const source = specOf(page)?.source ?? null
    const p = source === null ? [] : await useBackend().contentPaths(source)
    const m = new Map(paths.value)
    m.set(page, p)
    paths.value = m
    return p
  } catch (e) {
    notify(t('msg.text_failed'), errorMessage(e), 'error')
    return []
  }
}

const runKey = (page: number, run: number) => `${page}:${run}`
const originalRunText = (page: number, run: number) => runs.value.get(page)?.find(r => r.index === run)?.text
const effectiveRunText = (page: number, run: number) => textEdits.value.get(runKey(page, run))?.text ?? originalRunText(page, run) ?? ''

const effectiveRunStyles = (page: number, run: number) => textEdits.value.get(runKey(page, run))?.styles ?? []

function setRunText(page: number, run: number, text: string, fitTo?: number, styles: StyleSpan[] = []) {
  const original = originalRunText(page, run)
  const cur = textEdits.value.get(runKey(page, run))
  if (effectiveRunText(page, run) === text && cur?.fitTo === fitTo && JSON.stringify(cur?.styles ?? []) === JSON.stringify(styles)) return
  push({ kind: 'text', page, run, text, fitTo, styles }, `text:${page}:${run}`)
  scheduleCheck(page, run, text, original, fitTo, styles)
}

function scheduleCheck(page: number, run: number, text: string, original?: string, fitTo?: number, styles: StyleSpan[] = []) {
  const key = runKey(page, run)
  clearTimeout(checkTimers.get(key))
  if (text === original && !styles.length) {
    const m = new Map(checks.value)
    m.delete(key)
    checks.value = m
    return
  }
  checkTimers.set(key, setTimeout(async () => {
    try {
      const c = await useBackend().checkTextEdit({ page: specOf(page)?.source ?? page, run, text, fitTo, styles })
      const m = new Map(checks.value)
      m.set(key, c)
      checks.value = m
    } catch { /* la verifica è solo informativa */ }
  }, 250))
}

// ---- campi
function setValue(id: string, value: FieldValue) {
  pushField({ type: 'value', id, value }, `value:${id}`)
}

function updateField(id: string, patch: FieldPatch) {
  pushField({ type: 'update', id, patch }, `update:${id}:${Object.keys(patch).sort().join(',')}`)
}

function moveWidget(id: string, widgetIndex: number, rect: Rect) {
  pushField({ type: 'move', id, widget: widgetIndex, rect: round2(normalize(rect)) }, `move:${id}:${widgetIndex}`)
}

function deleteField(id: string) {
  pushField({ type: 'delete', id, border: deleteBorder.value })
  if (selectedFieldId.value === id) selectedFieldId.value = null
}

const newId = () => `n${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`
const baseNames: Record<string, string> = { text: 'testo', multiline: 'nota', comb: 'caselle', checkbox: 'casella', radio: 'scelta', combo: 'menu', list: 'elenco', button: 'pulsante', signature: 'firma', unknown: 'campo' }

function takenNames() {
  return [...fields.value.values()].map(f => f.name)
}

/** `position`: posizione (da 1) della pagina sullo schermo; nei dati si usa la chiave. */
function addField(kind: FieldKind, position: number, rect: Rect) {
  const page = keyAt(position)
  const size = pageSizes.value[position - 1]
  const r = size ? clampRect(normalize(rect), size.w, size.h) : normalize(rect)
  const id = newId()
  const name = uniqueName(baseNames[kind] ?? 'campo', takenNames())
  const props: FieldPatch = { border: kind === 'checkbox' || kind === 'radio' ? [0, 0, 0] : [0.2, 0.2, 0.2], fontSize: 0 }
  if (kind === 'comb') props.maxLen = 10
  if (kind === 'combo' || kind === 'list') props.options = [1, 2].map(n => ({ value: t('field.default_option', { n }), label: t('field.default_option', { n }) }))
  const widgets = [{ page, rect: round2(r), exportValue: kind === 'radio' ? t('field.default_choice', { n: 1 }) : null }]
  pushField({ type: 'add', field: { id, name, kind, widgets, props } })
  selectedFieldId.value = id
  return id
}

function addRadioChoice(fieldId: string, page: number, rect: Rect) {
  const f = fields.value.get(fieldId)
  if (!f || f.kind !== 'radio') return
  // un nuovo widget richiede di ricreare il gruppo: si elimina e si ricrea con tutte le scelte
  const widgets = [...f.widgets.map(w => ({ page: w.page, rect: w.rect, exportValue: w.exportValue ?? null })), { page, rect: round2(normalize(rect)), exportValue: t('field.default_choice', { n: f.widgets.length + 1 }) }]
  pushField({ type: 'delete', id: fieldId, border: false })
  const props: FieldPatch = { border: f.border ? [...f.border] : [0, 0, 0], value: typeof f.value === 'string' ? f.value : undefined }
  pushField({ type: 'add', field: { id: fieldId, name: f.name, kind: 'radio', widgets, props } })
}

// ---- collisioni del testo modificato con campi e altro testo
function activeCollisions(page: number, run: number) {
  const c = checks.value.get(runKey(page, run))
  if (!c || !c.ok) return null
  const end = c.x + c.naturalWidth
  // le posizioni dei campi sono quelle attuali (possono essere già state spostate)
  const items = c.collisions.flatMap((col) => {
    if (col.kind !== 'field') return [col]
    const w = col.id ? fields.value.get(col.id)?.widgets[col.widget ?? 0] : undefined
    return w && w.page === page && w.rect[0] < end - 0.5 && w.rect[0] >= c.x + c.oldWidth - 2 ? [{ ...col, rect: w.rect }] : []
  })
  const left = items.length ? Math.min(...items.map(i => i.rect[0])) : null
  const available = left === null ? null : Math.max(0, left - 2 - c.x)
  // risolto: il testo è stato stretto e ora sta nello spazio libero
  const resolved = c.fit !== null && available !== null && c.newWidth <= available + 1
  return { check: c, items, available, resolved, fitPossible: available !== null && c.naturalWidth > 0 && available / c.naturalWidth >= 0.6 }
}

function fitRun(page: number, run: number) {
  const a = activeCollisions(page, run)
  if (a?.available) setRunText(page, run, effectiveRunText(page, run), a.available, effectiveRunStyles(page, run))
}

function unfitRun(page: number, run: number) {
  setRunText(page, run, effectiveRunText(page, run), undefined, effectiveRunStyles(page, run))
}

/** Sposta a destra (restringendoli se serve) i campi coperti dal testo. Restituisce false se non c'è spazio. */
function shiftFieldsForRun(page: number, run: number) {
  const a = activeCollisions(page, run)
  const spec = specOf(page)
  const size = spec ? { w: spec.width, h: spec.height } : undefined
  if (!a || !size) return false
  const targets = a.items.filter(i => i.kind === 'field' && i.id)
  // ostacoli oltre il campo: altro testo della pagina e gli altri campi
  const ids = new Set(targets.map(t => t.id))
  const obstacles: Obstacle[] = []
  for (const r of runs.value.get(page) ?? []) {
    if (r.index !== run) obstacles.push({ x1: r.x, x2: r.x + r.width, y1: r.y - 0.22 * r.size, y2: r.y + 0.85 * r.size })
  }
  for (const f of fields.value.values()) {
    if (ids.has(f.id)) continue
    for (const w of f.widgets) if (w.page === page) obstacles.push({ x1: w.rect[0], x2: w.rect[2], y1: w.rect[1], y2: w.rect[3] })
  }
  const plan = planShift(targets.map(t => t.rect), a.check.x + a.check.naturalWidth, obstacles, size.w)
  if (!plan) {
    notify(t('msg.no_space'), undefined, 'warning')
    return false
  }
  targets.forEach((tg, i) => moveWidget(tg.id!, tg.widget ?? 0, plan[i]!))
  return true
}

// ---- testo libero, linee, rettangoli, intestazione e pagine
function pushItem(op: ItemOp, key?: string) {
  push({ kind: 'item', op }, key)
}

let itemSeq = 0
const newItemId = () => `i${Date.now().toString(36)}${(itemSeq++).toString(36)}`

function addItem(item: ContentItem) {
  pushItem({ type: 'add', item })
  selectedItemId.value = item.id
  selectedFieldId.value = null
  selectedRun.value = null
}

function addTextBox(position: number, rect: Rect) {
  addItem({ type: 'text', id: newItemId(), page: keyAt(position), rect: round2(normalize(rect)), text: t('item.default_text'), family: 'sans', bold: false, italic: false, size: 12, color: [0, 0, 0], align: 0 })
}

function addLine(position: number, x1: number, y1: number, x2: number, y2: number) {
  addItem({ type: 'line', id: newItemId(), page: keyAt(position), x1, y1, x2, y2, width: 1, color: [0, 0, 0], dashed: false })
}

function addRect(position: number, rect: Rect) {
  addItem({ type: 'rect', id: newItemId(), page: keyAt(position), rect: round2(normalize(rect)), width: 1, stroke: [0, 0, 0], fill: null })
}

function updateItem(id: string, patch: Partial<ContentItem>) {
  pushItem({ type: 'update', id, patch }, `item:${id}:${Object.keys(patch).sort().join(',')}`)
}

function deleteItem(id: string) {
  pushItem({ type: 'delete', id })
  if (selectedItemId.value === id) selectedItemId.value = null
}

function selectItem(id: string | null) {
  if (group.value.size) group.value = new Set()
  selectedItemId.value = id
  if (id) {
    selectedFieldId.value = null
    selectedRun.value = null
    const page = posOf(items.value.find(i => i.id === id)?.page ?? 0)
    if (page && page !== currentPage.value) goToPage(page)
  }
}

function setHeaderFooter(value: HeaderFooter | null) {
  push({ kind: 'headerFooter', value })
}

/** Aggiunge una pagina bianca in fondo, grande come l'ultima. */
function addPage(size?: PageSize) {
  const last = pageSizes.value.at(-1)
  const s = size ?? (last ? { width: last.w, height: last.h } : { width: 595.28, height: 841.89 })
  push({ kind: 'page', size: s })
  goToPage(pageCount.value)
}

function pushPageOp(op: PageOp) {
  push({ kind: 'pages', op })
  // la vista mostra il PDF dell'anteprima: va rigenerato subito, altrimenti le pagine sarebbero in un ordine sbagliato
  clearTimeout(previewTimer)
  void refreshPreview()
}

/** Elimina la pagina in questa posizione (da 1), con i suoi campi ed elementi. Si può annullare. */
function deletePage(position: number) {
  if (pageCount.value <= 1 || position < 1 || position > pageCount.value) return
  pushPageOp({ type: 'delete', key: keyAt(position) })
  revalidateSelection()
  goToPage(Math.min(position, pageCount.value))
}

/** Copia la pagina subito dopo l'originale. La copia ha contenuto ed elementi liberi, ma non i campi del modulo. */
function duplicatePage(position: number) {
  if (position < 1 || position > pageCount.value) return
  pushPageOp({ type: 'duplicate', key: keyAt(position), newKey: pageState.value.nextKey })
  goToPage(position + 1)
}

/** Sposta la pagina dalla posizione `from` alla posizione `to` (da 1). */
function movePage(from: number, to: number) {
  if (from === to || from < 1 || to < 1 || from > pageCount.value || to > pageCount.value) return
  pushPageOp({ type: 'move', key: keyAt(from), to: to - 1 })
  goToPage(to)
}

function copyField(id: string | null = selectedFieldId.value) {
  const f = id ? fields.value.get(id) : null
  if (f) clipboard.value = structuredClone(f)
}

/** `page`: chiave della pagina (di default quella visibile). */
function pasteField(page: number = keyAt(currentPage.value), offset = 12) {
  const src = clipboard.value
  if (!src) return null
  const id = newId()
  const name = uniqueName(src.name, takenNames())
  const widgets = src.widgets.map(w => ({
    page: src.widgets.length === 1 ? page : w.page,
    rect: round2([w.rect[0] + offset, w.rect[1] - offset, w.rect[2] + offset, w.rect[3] - offset] as Rect),
    exportValue: w.exportValue ?? null
  }))
  const props: FieldPatch = {
    maxLen: src.maxLen ?? undefined,
    readOnly: src.readOnly,
    required: src.required,
    fontSize: src.fontSize,
    quadding: src.quadding,
    options: src.options,
    tooltip: src.tooltip ?? undefined,
    background: src.background ? [...src.background] : [],
    border: src.border ? [...src.border] : [],
    value: src.kind === 'checkbox' ? false : undefined
  }
  pushField({ type: 'add', field: { id, name, kind: src.kind, widgets, props } })
  selectedFieldId.value = id
  return id
}

function duplicateField(id: string | null = selectedFieldId.value) {
  if (!id) return
  copyField(id)
  const f = fields.value.get(id)
  return pasteField(f?.widgets[0]?.page)
}

// ---- selezione multipla
/** Chiavi degli elementi selezionati ora, sia che siano uno solo sia un gruppo. */
function currentKeys(): Set<string> {
  if (group.value.size) return new Set(group.value)
  const keys = new Set<string>()
  const f = selectedFieldId.value ? fields.value.get(selectedFieldId.value) : null
  f?.widgets.forEach((_, i) => keys.add(widgetKey(f.id, i)))
  if (selectedItemId.value) keys.add(itemKey(selectedItemId.value))
  return keys
}

/** Imposta la selezione: da due elementi in su è un gruppo, con uno solo è la selezione normale. */
function setGroup(keys: Set<string>) {
  // il contenuto originale non ha una selezione singola propria: anche uno solo forma un gruppo
  if (keys.size >= 2 || (keys.size === 1 && isContentKey([...keys][0]!))) {
    group.value = keys
    selectedFieldId.value = null
    selectedItemId.value = null
    selectedRun.value = null
    return
  }
  group.value = new Set()
  const k = [...keys][0]
  if (!k) {
    selectedFieldId.value = null
    selectedItemId.value = null
  } else if (k.startsWith('i:')) {
    selectItem(k.slice(2))
  } else {
    selectField(/^f:(.*):\d+$/.exec(k)![1]!)
  }
}

function clearSelection() {
  group.value = new Set()
  selectedFieldId.value = null
  selectedItemId.value = null
  selectedRun.value = null
}

/** Seleziona un solo elemento originale (riga di testo o tracciato). */
function selectContent(key: string) {
  setGroup(new Set([key]))
}

/** Aggiunge o toglie un elemento dalla selezione (clic con Maiusc, Cmd o Ctrl). */
function toggleSelect(key: string) {
  const keys = currentKeys()
  if (keys.has(key)) keys.delete(key)
  else keys.add(key)
  setGroup(keys)
}

/** Seleziona gli elementi della pagina in questa posizione che toccano il rettangolo (coordinate PDF). */
function selectInRect(position: number, rect: Rect, additive: boolean) {
  const keys = additive ? currentKeys() : new Set<string>()
  for (const { field, widgetIndex } of widgetsByPage.value.get(position) ?? []) {
    if (intersects(rect, field.widgets[widgetIndex]!.rect)) keys.add(widgetKey(field.id, widgetIndex))
  }
  for (const i of itemsByPage.value.get(position) ?? []) {
    if (intersects(rect, itemBounds(i))) keys.add(itemKey(i.id))
  }
  // righe di testo e tracciati originali: solo quelli che stanno per intero nel rettangolo,
  // altrimenti le cornici grandi verrebbero sempre prese
  const page = keyAt(position)
  for (const r of runs.value.get(page) ?? []) {
    const k = contentRunKey(page, r.index)
    if (!contentDeleted.value.has(k) && contains(rect, contentRect('run', page, r.index, runBounds(r)))) keys.add(k)
  }
  for (const p of paths.value.get(page) ?? []) {
    const k = pathKey(page, p.index)
    if (!contentDeleted.value.has(k) && contains(rect, contentRect('path', page, p.index, p.rect))) keys.add(k)
  }
  setGroup(keys)
}

function selectAllOnPage(position: number = currentPage.value) {
  const size = pageSizes.value[position - 1]
  if (size) selectInRect(position, [0, 0, size.w, size.h], false)
}

const r2 = (v: number) => Math.round(v * 100) / 100

/** Riquadro di un elemento originale nella posizione attuale, con lo spostamento già fatto. */
function contentRect(target: 'run' | 'path', page: number, index: number, base: Rect): Rect {
  const o = contentOffsets.value.get(target === 'run' ? contentRunKey(page, index) : pathKey(page, index))
  return o ? moveRect(base, o.dx, o.dy) : base
}

interface Member { key: string, page: number, rect: Rect, widget?: { id: string, index: number }, item?: ContentItem, content?: { target: 'run' | 'path', index: number } }

function groupMembers(): Member[] {
  const out: Member[] = []
  for (const key of group.value) {
    const m = /^f:(.*):(\d+)$/.exec(key)
    const c = /^([rp]):(\d+):(\d+)$/.exec(key)
    if (c) {
      const page = Number(c[2])
      const index = Number(c[3])
      const target = c[1] === 'r' ? 'run' : 'path'
      const base = target === 'run' ? runs.value.get(page)?.find(r => r.index === index) : paths.value.get(page)?.find(p => p.index === index)
      if (base) out.push({ key, page, rect: contentRect(target, page, index, 'size' in base ? runBounds(base) : base.rect), content: { target, index } })
    } else if (m) {
      const w = fields.value.get(m[1]!)?.widgets[Number(m[2])]
      if (w) out.push({ key, page: w.page, rect: w.rect, widget: { id: m[1]!, index: Number(m[2]) } })
    } else {
      const item = items.value.find(i => itemKey(i.id) === key)
      if (item) out.push({ key, page: item.page, rect: itemBounds(item), item })
    }
  }
  return out
}

const boundsOf = (members: Member[]) => members.map((m) => {
  const spec = specOf(m.page)
  return { rect: m.rect, pageW: spec?.width ?? Infinity, pageH: spec?.height ?? Infinity }
})

/** Sposta tutta la selezione di (dx, dy) punti PDF, senza far uscire nessun elemento dalla pagina. Un solo passo di annulla. */
function moveSelection(dx0: number, dy0: number) {
  const members = groupMembers()
  const { dx, dy } = clampGroupDelta(boundsOf(members), dx0, dy0)
  if (!dx && !dy) return
  // il bordo di un campo che si sposta insieme al suo riquadro non va spostato due volte
  const boxes = members.filter(m => m.content?.target === 'path').map(m => m.rect)
  const ops: HistoryOp[] = members.map((m) => {
    if (m.content) {
      const cur = contentOffsets.value.get(m.content.target === 'run' ? contentRunKey(m.page, m.content.index) : pathKey(m.page, m.content.index))
      return { kind: 'content', move: { target: m.content.target, page: m.page, index: m.content.index, dx: r2((cur?.dx ?? 0) + dx), dy: r2((cur?.dy ?? 0) + dy) } }
    }
    if (m.widget) return { kind: 'field', op: { type: 'move', id: m.widget.id, widget: m.widget.index, rect: round2(moveRect(m.rect, dx, dy)), border: !boxes.some(b => isBorderOf(b, m.rect)) } }
    const moved = itemMoved(m.item!, dx, dy)
    const patch = moved.type === 'line'
      ? { x1: r2(moved.x1), y1: r2(moved.y1), x2: r2(moved.x2), y2: r2(moved.y2) }
      : { rect: round2(moved.rect) }
    return { kind: 'item', op: { type: 'update', id: m.item!.id, patch } }
  })
  pushBatch(ops, `group:${[...group.value].sort().join('|')}`)
}

/** Trascina tutta la selezione con il mouse; `scale` sono i pixel per punto della pagina. */
function beginGroupDrag(e: PointerEvent, scale: number) {
  const startX = e.clientX
  const startY = e.clientY
  const bounded = boundsOf(groupMembers())
  let moved = false
  const onMove = (ev: PointerEvent) => {
    if (!moved && Math.hypot(ev.clientX - startX, ev.clientY - startY) < 3) return
    moved = true
    const dx = snap((ev.clientX - startX) / scale, gridSize.value)
    const dy = snap(-(ev.clientY - startY) / scale, gridSize.value)
    groupDrag.value = clampGroupDelta(bounded, dx, dy)
  }
  const onUp = () => {
    window.removeEventListener('pointermove', onMove)
    const g = groupDrag.value
    groupDrag.value = null
    if (moved && g) moveSelection(g.dx, g.dy)
  }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp, { once: true })
}

/** Elimina tutti gli elementi selezionati, anche righe, linee e immagini del documento (un campo con più widget si elimina intero). */
function deleteSelection() {
  const fieldIds = new Set<string>()
  const itemIds = new Set<string>()
  for (const m of groupMembers()) {
    if (m.widget) fieldIds.add(m.widget.id)
    else if (m.item) itemIds.add(m.item.id)
  }
  const content = groupMembers().filter(m => m.content)
  const ops: HistoryOp[] = [
    ...[...fieldIds].map(id => ({ kind: 'field', op: { type: 'delete', id, border: deleteBorder.value } }) as HistoryOp),
    ...[...itemIds].map(id => ({ kind: 'item', op: { type: 'delete', id } }) as HistoryOp),
    ...content.map(m => ({ kind: 'contentDelete', target: m.content!.target, page: m.page, index: m.content!.index }) as HistoryOp)
  ]
  pushBatch(ops)
  clearSelection()
}

// ---- navigazione
function goToPage(page: number) {
  const p = Math.min(Math.max(1, page), pageCount.value || 1)
  currentPage.value = p
  scrollRequest.value = { page: p, tick: scrollRequest.value.tick + 1 }
}

function selectField(id: string | null) {
  if (group.value.size) group.value = new Set()
  selectedFieldId.value = id
  if (id) {
    selectedRun.value = null
    selectedItemId.value = null
  }
  const f = id ? fields.value.get(id) : null
  const pos = posOf(f?.widgets[0]?.page ?? 0)
  if (pos && pos !== currentPage.value) goToPage(pos)
}

function setZoom(z: number) {
  fit.value = 'custom'
  zoom.value = Math.min(400, Math.max(25, Math.round(z)))
}

const scale = (containerWidth: number, containerHeight: number, page = 1) => {
  const size = pageSizes.value[page - 1]
  if (!size) return PX_PER_PT
  if (fit.value === 'width') return Math.max(0.1, (containerWidth - 48) / size.w)
  if (fit.value === 'page') return Math.max(0.1, Math.min((containerWidth - 48) / size.w, (containerHeight - 48) / size.h))
  return (zoom.value / 100) * PX_PER_PT
}

// ---- esportazione e progetto
const exportRequest = () => toExportRequest(history.value, cursor.value, baseSizes.value, originalRunText)

async function exportPdf() {
  const d = info.value
  if (!d) return false
  const backend = useBackend()
  const base = d.name.replace(/\.pdf$/i, '')
  try {
    const out = await backend.pickExportPath(`${base}_modificato.pdf`)
    if (!out) return false
    loading.value = true
    const r = await backend.exportDocument(exportRequest(), out)
    const fb = r.textResults.filter(t => t.usedFallback).length
    const over = r.textResults.filter(t => t.newWidth > t.oldWidth * 1.02).length
    const notes = [fb ? t('msg.fallback_rows', { n: fb }) : '', over ? t('msg.overflow_rows', { n: over }) : ''].filter(Boolean).join(', ')
    notify(t('msg.exported'), `${out}${notes ? ` · ${notes}` : ''}`, notes ? 'warning' : 'success')
    return true
  } catch (e) {
    notify(t('msg.export_failed'), errorMessage(e), 'error')
    return false
  } finally {
    loading.value = false
  }
}

async function saveProject() {
  const d = info.value
  if (!d) return
  const backend = useBackend()
  try {
    const path = await backend.pickProjectSave(`${d.name.replace(/\.pdf$/i, '')}.dbproj`)
    if (!path) return
    await backend.saveProject(path, { version: 1, sourcePath: d.path, blank: blankSpec.value, edits: exportRequest() })
    savedCursor.value = cursor.value
    notify(t('msg.project_saved'), path, 'success')
  } catch (e) {
    notify(t('msg.save_failed'), errorMessage(e), 'error')
  }
}

async function openProject() {
  if (!(await confirmDiscard())) return
  const backend = useBackend()
  try {
    const path = await backend.pickProjectOpen()
    if (!path) return
    const p = await backend.loadProject(path)
    const opened = p.blank
      ? await load(() => backend.newDocument(p.blank!.width, p.blank!.height, p.blank!.pages), p.blank)
      : await openFromPath(p.sourcePath)
    if (!opened) return
    const ops = historyFromRequest(p.edits)
    history.value = ops
    cursor.value = ops.length
    savedCursor.value = ops.length
    for (const t of p.edits.textEdits) await loadRuns(t.page)
    if (ops.length) schedulePreview()
  } catch (e) {
    notify(t('msg.project_open_failed'), errorMessage(e), 'error')
  }
}

export function useEditor() {
  toast ??= useToast()
  return {
    // stato
    info, pdf, dialogs, pageSizes, pageCount, pageList, items, itemsByPage, headerFooter, selectedItemId, selectedItem, blankSpec, loading, previewing, editingRun, deleteBorder, tool, drawKind, zoom, fit, currentPage, scrollRequest, selectedFieldId, selectedRun,
    group, groupDrag, paths, contentOffsets, contentDeleted, loadPaths, showFieldBoxes, mergeBorders, gridSize, pageScaleNow, clipboard, checks, runs,
    fields, textEdits, dirty, canUndo, canRedo, widgetsByPage, selectedField,
    // azioni
    toggleSelect, selectContent, selectInRect, selectAllOnPage, clearSelection, moveSelection, beginGroupDrag, deleteSelection, keyAt, posOf, pageNumber, deletePage, duplicatePage, movePage, openFromPath, newDocument, openDialog, addItem, addTextBox, addLine, addRect, updateItem, deleteItem, selectItem, setHeaderFooter, addPage, confirmDiscard, loadRuns, originalRunText, effectiveRunText, effectiveRunStyles, setRunText,
    setValue, updateField, moveWidget, deleteField, addField, addRadioChoice, copyField, pasteField, duplicateField,
    activeCollisions, fitRun, unfitRun, shiftFieldsForRun, undo, redo, goToPage, selectField, setZoom, scale,
    exportPdf, saveProject, openProject, notify, takenNames
  }
}
