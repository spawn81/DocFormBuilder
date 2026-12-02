import type { PDFDocumentProxy } from 'pdfjs-dist'
import type { DocInfo, Field, FieldKind, FieldOp, FieldPatch, FieldValue, HistoryOp, Rect, TextCheck, TextRun } from '#shared/types/doc'
import { PX_PER_PT, clampRect, normalize, round2 } from '~/utils/geometry'
import type { Obstacle } from '~/utils/textFit'
import { reduceFields, reduceTextEdits, toExportRequest, uniqueName } from '~/utils/fieldModel'
import { planShift } from '~/utils/textFit'
import { loadPdfjs } from '~/utils/pdfjs'
import { errorMessage, useBackend } from './useBackend'

export type Tool = 'select' | 'text' | 'fill' | 'draw'
export type FitMode = 'custom' | 'width' | 'page'

export interface PlacedWidget {
  field: Field
  widgetIndex: number
}

const MAX_HISTORY = 5000

// ---- stato condiviso (l'app gira solo lato client)
const info = shallowRef<DocInfo | null>(null)
const pdf = shallowRef<PDFDocumentProxy | null>(null)
const pageSizes = shallowRef<{ w: number, h: number }[]>([])
const history = shallowRef<HistoryOp[]>([])
const cursor = ref(0)
const savedCursor = ref(0)
const runs = shallowRef(new Map<number, TextRun[]>())
const checks = shallowRef(new Map<string, TextCheck>())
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
const clipboard = shallowRef<Field | null>(null)
const showFieldBoxes = ref(true)
const gridSize = ref(0)
const pageScaleNow = ref(PX_PER_PT)

const fields = computed(() => (info.value ? reduceFields(info.value.fields, history.value, cursor.value) : new Map<string, Field>()))
const textEdits = computed(() => reduceTextEdits(history.value, cursor.value))
const dirty = computed(() => cursor.value !== savedCursor.value)
const canUndo = computed(() => cursor.value > 0)
const canRedo = computed(() => cursor.value < history.value.length)

const widgetsByPage = computed(() => {
  const m = new Map<number, PlacedWidget[]>()
  for (const field of fields.value.values()) {
    field.widgets.forEach((w, widgetIndex) => {
      const list = m.get(w.page) ?? []
      list.push({ field, widgetIndex })
      m.set(w.page, list)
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
  return op.kind === 'text' || (op.kind === 'field' && (op.op.type === 'delete' || op.op.type === 'move'))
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

function undo() {
  if (!canUndo.value) return
  cursor.value -= 1
  coalesceKey = null
  revalidateSelection()
  schedulePreview()
}

function redo() {
  if (!canRedo.value) return
  cursor.value += 1
  coalesceKey = null
  revalidateSelection()
  schedulePreview()
}

function revalidateSelection() {
  if (selectedFieldId.value && !fields.value.has(selectedFieldId.value)) selectedFieldId.value = null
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
  checks.value = new Map()
  selectedFieldId.value = null
  selectedRun.value = null
  currentPage.value = 1
  coalesceKey = null
  for (const t of checkTimers.values()) clearTimeout(t)
  checkTimers = new Map()
}

async function openFromPath(path: string) {
  const backend = useBackend()
  loading.value = true
  try {
    const d = await backend.openDocument(path)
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
    pageSizes.value = sizes
    tool.value = 'select'
    if (d.hasXfa) notify(t('msg.xfa_title'), t('msg.xfa_text'), 'warning')
    return true
  } catch (e) {
    notify(t('msg.open_failed'), errorMessage(e), 'error')
    return false
  } finally {
    loading.value = false
  }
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
    const r = await useBackend().textRuns(page)
    const m = new Map(runs.value)
    m.set(page, r)
    runs.value = m
    return r
  } catch (e) {
    notify(t('msg.text_failed'), errorMessage(e), 'error')
    return []
  }
}

const runKey = (page: number, run: number) => `${page}:${run}`
const originalRunText = (page: number, run: number) => runs.value.get(page)?.find(r => r.index === run)?.text
const effectiveRunText = (page: number, run: number) => textEdits.value.get(runKey(page, run))?.text ?? originalRunText(page, run) ?? ''

function setRunText(page: number, run: number, text: string, fitTo?: number) {
  const original = originalRunText(page, run)
  if (effectiveRunText(page, run) === text && textEdits.value.get(runKey(page, run))?.fitTo === fitTo) return
  push({ kind: 'text', page, run, text, fitTo }, `text:${page}:${run}`)
  scheduleCheck(page, run, text, original, fitTo)
}

function scheduleCheck(page: number, run: number, text: string, original?: string, fitTo?: number) {
  const key = runKey(page, run)
  clearTimeout(checkTimers.get(key))
  if (text === original) {
    const m = new Map(checks.value)
    m.delete(key)
    checks.value = m
    return
  }
  checkTimers.set(key, setTimeout(async () => {
    try {
      const c = await useBackend().checkTextEdit({ page, run, text, fitTo })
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

function addField(kind: FieldKind, page: number, rect: Rect) {
  const size = pageSizes.value[page - 1]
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
    return w && w.rect[0] < end - 0.5 && w.rect[0] >= c.x + c.oldWidth - 2 ? [{ ...col, rect: w.rect }] : []
  })
  const left = items.length ? Math.min(...items.map(i => i.rect[0])) : null
  const available = left === null ? null : Math.max(0, left - 2 - c.x)
  // risolto: il testo è stato stretto e ora sta nello spazio libero
  const resolved = c.fit !== null && available !== null && c.newWidth <= available + 1
  return { check: c, items, available, resolved, fitPossible: available !== null && c.naturalWidth > 0 && available / c.naturalWidth >= 0.6 }
}

function fitRun(page: number, run: number) {
  const a = activeCollisions(page, run)
  if (a?.available) setRunText(page, run, effectiveRunText(page, run), a.available)
}

function unfitRun(page: number, run: number) {
  setRunText(page, run, effectiveRunText(page, run), undefined)
}

/** Sposta a destra (restringendoli se serve) i campi coperti dal testo. Restituisce false se non c'è spazio. */
function shiftFieldsForRun(page: number, run: number) {
  const a = activeCollisions(page, run)
  const size = pageSizes.value[page - 1]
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

function copyField(id: string | null = selectedFieldId.value) {
  const f = id ? fields.value.get(id) : null
  if (f) clipboard.value = structuredClone(f)
}

function pasteField(page: number = currentPage.value, offset = 12) {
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
  return pasteField(f?.widgets[0]?.page ?? currentPage.value)
}

// ---- navigazione
function goToPage(page: number) {
  const p = Math.min(Math.max(1, page), info.value?.pages ?? 1)
  currentPage.value = p
  scrollRequest.value = { page: p, tick: scrollRequest.value.tick + 1 }
}

function selectField(id: string | null) {
  selectedFieldId.value = id
  if (id) selectedRun.value = null
  const f = id ? fields.value.get(id) : null
  const w = f?.widgets[0]
  if (w && w.page !== currentPage.value) goToPage(w.page)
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
const exportRequest = () => toExportRequest(history.value, cursor.value, originalRunText)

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
    await backend.saveProject(path, { version: 1, sourcePath: d.path, edits: exportRequest() })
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
    if (!(await openFromPath(p.sourcePath))) return
    const ops: HistoryOp[] = [
      ...p.edits.fieldOps.map(op => ({ kind: 'field', op }) as HistoryOp),
      ...p.edits.textEdits.map(t => ({ kind: 'text', page: t.page, run: t.run, text: t.text }) as HistoryOp)
    ]
    history.value = ops
    cursor.value = ops.length
    savedCursor.value = ops.length
    for (const t of p.edits.textEdits) await loadRuns(t.page)
  } catch (e) {
    notify(t('msg.project_open_failed'), errorMessage(e), 'error')
  }
}

export function useEditor() {
  toast ??= useToast()
  return {
    // stato
    info, pdf, pageSizes, loading, previewing, editingRun, deleteBorder, tool, drawKind, zoom, fit, currentPage, scrollRequest, selectedFieldId, selectedRun,
    showFieldBoxes, gridSize, pageScaleNow, clipboard, checks, runs,
    fields, textEdits, dirty, canUndo, canRedo, widgetsByPage, selectedField,
    // azioni
    openFromPath, openDialog, confirmDiscard, loadRuns, originalRunText, effectiveRunText, setRunText,
    setValue, updateField, moveWidget, deleteField, addField, addRadioChoice, copyField, pasteField, duplicateField,
    activeCollisions, fitRun, unfitRun, shiftFieldsForRun, undo, redo, goToPage, selectField, setZoom, scale,
    exportPdf, saveProject, openProject, notify, takenNames
  }
}
