<script setup lang="ts">
import type { ContentItem, Rect } from '#shared/types/doc'
import type { Handle } from '~/utils/geometry'
import { clampRect, moveRect, normalize, resizeRect, round2, snap } from '~/utils/geometry'
import { itemKey, itemMoved } from '~/utils/selection'

const props = defineProps<{ page: number, scale: number, pageWidth: number, pageHeight: number }>()
const editor = useEditor()
const { tool, selectedItemId, gridSize } = editor

const items = computed(() => editor.itemsByPage.value.get(props.page) ?? [])
const s = computed(() => props.scale)
const isSelect = computed(() => tool.value === 'select')
const drawing = computed(() => tool.value === 'textbox' || tool.value === 'line' || tool.value === 'rect')

const handles: { h: Handle, style: Record<string, string>, cursor: string }[] = [
  { h: 'nw', style: { left: '0', top: '0' }, cursor: 'nwse-resize' },
  { h: 'n', style: { left: '50%', top: '0' }, cursor: 'ns-resize' },
  { h: 'ne', style: { left: '100%', top: '0' }, cursor: 'nesw-resize' },
  { h: 'e', style: { left: '100%', top: '50%' }, cursor: 'ew-resize' },
  { h: 'se', style: { left: '100%', top: '100%' }, cursor: 'nwse-resize' },
  { h: 's', style: { left: '50%', top: '100%' }, cursor: 'ns-resize' },
  { h: 'sw', style: { left: '0', top: '100%' }, cursor: 'nesw-resize' },
  { h: 'w', style: { left: '0', top: '50%' }, cursor: 'ew-resize' }
]

/** Riquadro che contiene l'elemento (le linee hanno almeno 6 punti di spessore per poterle cliccare). */
function bbox(i: ContentItem): Rect {
  if (i.type === 'line') {
    const r = normalize([i.x1, i.y1, i.x2, i.y2])
    const pad = Math.max(0, (6 - (r[3] - r[1])) / 2)
    const padX = Math.max(0, (6 - (r[2] - r[0])) / 2)
    return [r[0] - padX, r[1] - pad, r[2] + padX, r[3] + pad]
  }
  return normalize(i.rect)
}

interface Drag {
  id: string
  mode: 'move' | Handle | 'p1' | 'p2'
  startX: number
  startY: number
  origin: ContentItem
  current: ContentItem
  moved: boolean
}

const drag = ref<Drag | null>(null)
const inGroup = (i: ContentItem) => editor.group.value.has(itemKey(i.id))
const shown = (i: ContentItem) => {
  if (drag.value?.id === i.id) return drag.value.current
  const g = editor.groupDrag.value
  return g && inGroup(i) ? itemMoved(i, g.dx, g.dy) : i
}

function boxStyle(i: ContentItem) {
  const r = bbox(shown(i))
  const k = s.value
  return { left: `${r[0] * k}px`, top: `${(props.pageHeight - r[3]) * k}px`, width: `${(r[2] - r[0]) * k}px`, height: `${(r[3] - r[1]) * k}px` }
}

function startDrag(e: PointerEvent, item: ContentItem, mode: Drag['mode']) {
  if (!isSelect.value || e.button !== 0) return
  e.preventDefault()
  e.stopPropagation()
  if (mode === 'move' && (e.shiftKey || e.metaKey || e.ctrlKey)) {
    editor.toggleSelect(itemKey(item.id))
    return
  }
  if (mode === 'move' && inGroup(item)) {
    editor.beginGroupDrag(e, s.value)
    return
  }
  editor.selectItem(item.id)
  drag.value = { id: item.id, mode, startX: e.clientX, startY: e.clientY, origin: item, current: item, moved: false }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp, { once: true })
}

function applyDelta(o: ContentItem, mode: Drag['mode'], dx: number, dy: number): ContentItem {
  if (o.type === 'line') {
    if (mode === 'p1') return { ...o, x1: o.x1 + dx, y1: o.y1 + dy }
    if (mode === 'p2') return { ...o, x2: o.x2 + dx, y2: o.y2 + dy }
    return { ...o, x1: o.x1 + dx, y1: o.y1 + dy, x2: o.x2 + dx, y2: o.y2 + dy }
  }
  const rect = mode === 'move' ? moveRect(o.rect, dx, dy) : resizeRect(o.rect, mode as Handle, dx, dy)
  return { ...o, rect: mode === 'move' ? clampRect(rect, props.pageWidth, props.pageHeight) : rect }
}

function onMove(e: PointerEvent) {
  const d = drag.value
  if (!d) return
  if (!d.moved && Math.hypot(e.clientX - d.startX, e.clientY - d.startY) < 3) return
  const dx = snap((e.clientX - d.startX) / s.value, gridSize.value)
  const dy = snap(-(e.clientY - d.startY) / s.value, gridSize.value)
  drag.value = { ...d, moved: true, current: applyDelta(d.origin, d.mode, dx, dy) }
}

function onUp() {
  window.removeEventListener('pointermove', onMove)
  const d = drag.value
  drag.value = null
  if (!d?.moved) return
  const c = d.current
  if (c.type === 'line') editor.updateItem(c.id, { x1: c.x1, y1: c.y1, x2: c.x2, y2: c.y2 })
  else editor.updateItem(c.id, { rect: round2(c.rect) })
}

onBeforeUnmount(() => window.removeEventListener('pointermove', onMove))

// ---- disegno
const sketch = ref<{ x: number, y: number, x2: number, y2: number } | null>(null)

function pagePoint(e: PointerEvent) {
  const el = (e.currentTarget as HTMLElement).getBoundingClientRect()
  return { x: (e.clientX - el.left) / s.value, y: props.pageHeight - (e.clientY - el.top) / s.value }
}

function drawStart(e: PointerEvent) {
  if (e.button !== 0) return
  const p = pagePoint(e)
  sketch.value = { x: p.x, y: p.y, x2: p.x, y2: p.y }
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}

function drawMove(e: PointerEvent) {
  if (!sketch.value) return
  const p = pagePoint(e)
  sketch.value = { ...sketch.value, x2: p.x, y2: p.y }
}

function drawEnd() {
  const k = sketch.value
  sketch.value = null
  if (!k) return
  const small = Math.abs(k.x2 - k.x) < 6 && Math.abs(k.y2 - k.y) < 6
  if (tool.value === 'line') {
    if (small) return
    editor.addLine(props.page, k.x, k.y, k.x2, k.y2)
  } else {
    const r: Rect = small ? (tool.value === 'textbox' ? [k.x, k.y - 40, k.x + 160, k.y] : [k.x, k.y - 60, k.x + 100, k.y]) : [k.x, k.y, k.x2, k.y2]
    if (tool.value === 'textbox') editor.addTextBox(props.page, r)
    else editor.addRect(props.page, r)
  }
  tool.value = 'select'
}

const sketchBox = computed(() => {
  const k = sketch.value
  if (!k) return null
  const kk = s.value
  return { left: `${Math.min(k.x, k.x2) * kk}px`, top: `${(props.pageHeight - Math.max(k.y, k.y2)) * kk}px`, width: `${Math.abs(k.x2 - k.x) * kk}px`, height: `${Math.abs(k.y2 - k.y) * kk}px` }
})

const label = (i: ContentItem) => (i.type === 'text' ? `${t('tool.textbox')}: ${i.text.slice(0, 30)}` : i.type === 'line' ? t('tool.line') : t('tool.rect'))
</script>

<template>
  <div class="pointer-events-none absolute inset-0 overflow-hidden">
    <div
      v-for="i in items"
      :key="i.id"
      class="absolute box-border"
      :class="[
        isSelect ? 'pointer-events-auto cursor-move hover:outline-1 hover:outline-primary/60' : '',
        selectedItemId === i.id || inGroup(i) ? 'outline-2 outline-primary' : ''
      ]"
      :style="boxStyle(i)"
      role="button"
      :aria-label="label(i)"
      :tabindex="isSelect ? 0 : -1"
      @pointerdown="startDrag($event, i, 'move')"
      @keydown.enter="editor.selectItem(i.id)"
    >
      <template v-if="isSelect && selectedItemId === i.id">
        <template v-if="i.type === 'line'">
          <span
            class="absolute z-10 size-2 -translate-x-1/2 -translate-y-1/2 cursor-move border border-primary bg-white"
            :style="{ left: `${((shown(i) as typeof i).x1 - bbox(shown(i))[0]) * scale}px`, top: `${(bbox(shown(i))[3] - (shown(i) as typeof i).y1) * scale}px` }"
            @pointerdown="startDrag($event, i, 'p1')"
          />
          <span
            class="absolute z-10 size-2 -translate-x-1/2 -translate-y-1/2 cursor-move border border-primary bg-white"
            :style="{ left: `${((shown(i) as typeof i).x2 - bbox(shown(i))[0]) * scale}px`, top: `${(bbox(shown(i))[3] - (shown(i) as typeof i).y2) * scale}px` }"
            @pointerdown="startDrag($event, i, 'p2')"
          />
        </template>
        <template v-else>
          <span
            v-for="h in handles"
            :key="h.h"
            class="absolute z-10 size-2 -translate-x-1/2 -translate-y-1/2 border border-primary bg-white"
            :style="{ ...h.style, cursor: h.cursor }"
            @pointerdown="startDrag($event, i, h.h)"
          />
        </template>
      </template>
    </div>

    <div
      v-if="drawing"
      class="pointer-events-auto absolute inset-0 cursor-crosshair"
      @pointerdown="drawStart"
      @pointermove="drawMove"
      @pointerup="drawEnd"
    >
      <div
        v-if="sketchBox"
        class="absolute border border-primary bg-primary/15"
        :style="sketchBox"
      />
    </div>
  </div>
</template>
