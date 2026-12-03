<script setup lang="ts">
import type { Field, FieldValue, Rect } from '#shared/types/doc'
import type { Handle } from '~/utils/geometry'
import { alignGuides, clampRect, moveRect, resizeRect, round2, snap } from '~/utils/geometry'
import { widgetKey } from '~/utils/selection'

const props = defineProps<{ page: number, scale: number, pageWidth: number, pageHeight: number }>()
const editor = useEditor()
const { tool, drawKind, selectedFieldId, showFieldBoxes, gridSize } = editor

const placed = computed(() => editor.widgetsByPage.value.get(props.page) ?? [])
const s = computed(() => props.scale)

interface Drag {
  id: string
  index: number
  mode: 'move' | Handle
  startX: number
  startY: number
  origin: Rect
  current: Rect
  moved: boolean
}

const drag = ref<Drag | null>(null)
const guides = ref<{ x: number[], y: number[] }>({ x: [], y: [] })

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

const rectOf = (id: string, index: number, r: Rect): Rect => {
  if (drag.value && drag.value.id === id && drag.value.index === index) return drag.value.current
  const g = editor.groupDrag.value
  return g && editor.group.value.has(widgetKey(id, index)) ? moveRect(r, g.dx, g.dy) : r
}
const inGroup = (id: string, index: number) => editor.group.value.has(widgetKey(id, index))

function boxStyle(f: Field, index: number) {
  const r = rectOf(f.id, index, f.widgets[index]!.rect)
  const k = s.value
  const st: Record<string, string> = {
    left: `${r[0] * k}px`,
    top: `${(props.pageHeight - r[3]) * k}px`,
    width: `${(r[2] - r[0]) * k}px`,
    height: `${(r[3] - r[1]) * k}px`
  }
  if (f.background) st.backgroundColor = `rgb(${f.background.map(c => Math.round(c * 255)).join(' ')})`
  if (f.border) st.borderColor = `rgb(${f.border.map(c => Math.round(c * 255)).join(' ')})`
  return st
}

function fontPx(f: Field, index: number) {
  const r = rectOf(f.id, index, f.widgets[index]!.rect)
  const h = r[3] - r[1]
  const pt = f.fontSize > 0 ? f.fontSize : Math.min(12, Math.max(6, h * 0.62))
  return pt * s.value
}

const isFill = computed(() => tool.value === 'fill')
const isSelect = computed(() => tool.value === 'select')

// ---- trascinamento e ridimensionamento
function startDrag(e: PointerEvent, f: Field, index: number, mode: 'move' | Handle) {
  if (!isSelect.value || e.button !== 0) return
  e.preventDefault()
  e.stopPropagation()
  if (mode === 'move' && (e.shiftKey || e.metaKey || e.ctrlKey)) {
    editor.toggleSelect(widgetKey(f.id, index))
    return
  }
  if (mode === 'move' && inGroup(f.id, index)) {
    editor.beginGroupDrag(e, s.value)
    return
  }
  editor.selectField(f.id)
  const origin = [...f.widgets[index]!.rect] as Rect
  drag.value = { id: f.id, index, mode, startX: e.clientX, startY: e.clientY, origin, current: origin, moved: false }
  window.addEventListener('pointermove', onMove)
  window.addEventListener('pointerup', onUp, { once: true })
}

function onMove(e: PointerEvent) {
  const d = drag.value
  if (!d) return
  const dx = (e.clientX - d.startX) / s.value
  const dy = -(e.clientY - d.startY) / s.value
  if (!d.moved && Math.hypot(e.clientX - d.startX, e.clientY - d.startY) < 3) return
  d.moved = true
  let r: Rect
  if (d.mode === 'move') {
    r = moveRect(d.origin, snap(dx, gridSize.value), snap(dy, gridSize.value))
    const others = placed.value.filter(p => !(p.field.id === d.id && p.widgetIndex === d.index)).map(p => p.field.widgets[p.widgetIndex]!.rect)
    const g = e.altKey ? { dx: 0, dy: 0, x: [], y: [] } : alignGuides(r, others, 4 / s.value)
    r = moveRect(r, g.dx, g.dy)
    r = clampRect(r, props.pageWidth, props.pageHeight)
    guides.value = { x: g.x, y: g.y }
  } else {
    r = resizeRect(d.origin, d.mode, snap(dx, gridSize.value), snap(dy, gridSize.value))
  }
  drag.value = { ...d, current: r }
}

function onUp() {
  window.removeEventListener('pointermove', onMove)
  const d = drag.value
  drag.value = null
  guides.value = { x: [], y: [] }
  if (d?.moved) editor.moveWidget(d.id, d.index, round2(d.current))
}

onBeforeUnmount(() => window.removeEventListener('pointermove', onMove))

// ---- disegno di nuovi campi
const drawing = ref<{ x: number, y: number, rect: Rect } | null>(null)
const defaultSize: Record<string, [number, number]> = { text: [140, 20], multiline: [200, 60], comb: [160, 20], checkbox: [14, 14], radio: [14, 14], combo: [140, 20], list: [140, 60] }

function pagePoint(e: PointerEvent) {
  const el = (e.currentTarget as HTMLElement).getBoundingClientRect()
  return { x: (e.clientX - el.left) / s.value, y: props.pageHeight - (e.clientY - el.top) / s.value }
}

function drawStart(e: PointerEvent) {
  if (e.button !== 0) return
  const p = pagePoint(e)
  drawing.value = { x: p.x, y: p.y, rect: [p.x, p.y, p.x, p.y] }
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}

function drawMove(e: PointerEvent) {
  const d = drawing.value
  if (!d) return
  const p = pagePoint(e)
  drawing.value = { ...d, rect: [d.x, d.y, p.x, p.y] }
}

function drawEnd() {
  const d = drawing.value
  drawing.value = null
  if (!d) return
  let [x1, y1, x2, y2] = d.rect
  if (Math.abs(x2 - x1) < 6 || Math.abs(y2 - y1) < 6) {
    const [w, h] = defaultSize[drawKind.value] ?? [120, 20]
    x1 = d.x
    y2 = d.y
    x2 = x1 + w
    y1 = y2 - h
  }
  editor.addField(drawKind.value, props.page, snapRect([x1, y1, x2, y2]))
  tool.value = 'select'
}

const snapRect = (r: Rect): Rect => (gridSize.value > 0 ? r.map(v => snap(v, gridSize.value)) as Rect : r)

const drawBox = computed(() => {
  const r = drawing.value?.rect
  if (!r) return null
  const k = s.value
  return { left: `${Math.min(r[0], r[2]) * k}px`, top: `${(props.pageHeight - Math.max(r[1], r[3])) * k}px`, width: `${Math.abs(r[2] - r[0]) * k}px`, height: `${Math.abs(r[3] - r[1]) * k}px` }
})

// ---- valori
const text = (v: FieldValue | null) => (typeof v === 'string' ? v : Array.isArray(v) ? v.join(', ') : '')
const checked = (f: Field) => f.value === true
const radioOn = (f: Field, index: number) => typeof f.value === 'string' && f.value === f.widgets[index]?.exportValue

function onInput(f: Field, e: Event) {
  editor.setValue(f.id, (e.target as HTMLInputElement).value)
}

function selectLabel(f: Field) {
  const v = text(f.value)
  return f.options.find(o => o.value === v)?.label ?? v
}

const combWidth = (f: Field, index: number) => {
  const r = rectOf(f.id, index, f.widgets[index]!.rect)
  return ((r[2] - r[0]) * s.value) / Math.max(1, f.maxLen ?? 1)
}
</script>

<template>
  <div class="pointer-events-none absolute inset-0 overflow-hidden">
    <div
      v-for="pw in placed"
      :key="`${pw.field.id}:${pw.widgetIndex}`"
      class="absolute box-border overflow-hidden border"
      :class="[
        pw.field.border && showFieldBoxes ? '' : 'border-transparent',
        pw.field.background ? '' : (showFieldBoxes ? 'bg-primary/10 hover:bg-primary/20' : ''),
        selectedFieldId === pw.field.id || inGroup(pw.field.id, pw.widgetIndex) ? 'outline-2 outline-primary outline-offset-0' : 'focus-within:outline-2 focus-within:outline-primary',
        isSelect ? 'cursor-move' : '',
        tool === 'text' || tool === 'draw' ? 'pointer-events-none' : 'pointer-events-auto'
      ]"
      :style="boxStyle(pw.field, pw.widgetIndex)"
      :title="pw.field.tooltip || pw.field.name"
      @pointerdown="startDrag($event, pw.field, pw.widgetIndex, 'move')"
      @click.stop="isFill && editor.selectField(pw.field.id)"
    >
      <!-- testo -->
      <template v-if="['text', 'multiline', 'combo', 'list', 'comb'].includes(pw.field.kind)">
        <template v-if="isFill && !pw.field.readOnly && pw.field.kind === 'text'">
          <input
            class="size-full bg-transparent px-1 text-black outline-none"
            :value="text(pw.field.value)"
            :maxlength="pw.field.maxLen ?? undefined"
            :aria-label="pw.field.name"
            :style="{ fontSize: `${fontPx(pw.field, pw.widgetIndex)}px`, textAlign: ['left', 'center', 'right'][pw.field.quadding] as 'left' }"
            @input="onInput(pw.field, $event)"
            @focus="editor.selectField(pw.field.id)"
          >
        </template>
        <template v-else-if="isFill && !pw.field.readOnly && pw.field.kind === 'multiline'">
          <textarea
            class="size-full resize-none bg-transparent px-1 text-black outline-none"
            :value="text(pw.field.value)"
            :aria-label="pw.field.name"
            :style="{ fontSize: `${fontPx(pw.field, pw.widgetIndex)}px`, textAlign: ['left', 'center', 'right'][pw.field.quadding] as 'left' }"
            @input="onInput(pw.field, $event)"
            @focus="editor.selectField(pw.field.id)"
          />
        </template>
        <template v-else-if="isFill && !pw.field.readOnly && pw.field.kind === 'comb'">
          <input
            class="size-full bg-transparent font-mono text-black uppercase outline-none"
            :value="text(pw.field.value)"
            :maxlength="pw.field.maxLen ?? undefined"
            :aria-label="pw.field.name"
            :style="{
              fontSize: `${fontPx(pw.field, pw.widgetIndex)}px`,
              letterSpacing: `${combWidth(pw.field, pw.widgetIndex) - 0.6 * fontPx(pw.field, pw.widgetIndex)}px`,
              paddingLeft: `${(combWidth(pw.field, pw.widgetIndex) - 0.6 * fontPx(pw.field, pw.widgetIndex)) / 2}px`
            }"
            @input="onInput(pw.field, $event)"
            @focus="editor.selectField(pw.field.id)"
          >
        </template>
        <template v-else-if="isFill && !pw.field.readOnly && (pw.field.kind === 'combo' || pw.field.kind === 'list')">
          <select
            class="size-full bg-transparent px-0.5 text-black outline-none"
            :aria-label="pw.field.name"
            :style="{ fontSize: `${fontPx(pw.field, pw.widgetIndex)}px` }"
            @change="onInput(pw.field, $event)"
            @focus="editor.selectField(pw.field.id)"
          >
            <option
              value=""
              :selected="!text(pw.field.value)"
            >
              ---
            </option>
            <option
              v-for="o in pw.field.options"
              :key="o.value"
              :value="o.value"
              :selected="o.value === text(pw.field.value)"
            >
              {{ o.label }}
            </option>
          </select>
        </template>
        <template v-else>
          <div
            v-if="pw.field.kind === 'comb'"
            class="flex size-full items-center"
          >
            <span
              v-for="i in (pw.field.maxLen ?? 0)"
              :key="i"
              class="flex h-full items-center justify-center border-r border-black/30 font-mono text-black uppercase last:border-r-0"
              :style="{ width: `${combWidth(pw.field, pw.widgetIndex)}px`, fontSize: `${fontPx(pw.field, pw.widgetIndex)}px` }"
            >{{ text(pw.field.value)[i - 1] ?? '' }}</span>
          </div>
          <div
            v-else
            class="size-full truncate px-1 leading-tight text-black"
            :class="pw.field.kind === 'multiline' ? 'whitespace-pre-wrap' : 'flex items-center'"
            :style="{ fontSize: `${fontPx(pw.field, pw.widgetIndex)}px`, textAlign: ['left', 'center', 'right'][pw.field.quadding] as 'left' }"
          >
            {{ pw.field.kind === 'combo' || pw.field.kind === 'list' ? selectLabel(pw.field) : text(pw.field.value) }}
          </div>
        </template>
      </template>

      <!-- casella e radio -->
      <button
        v-else-if="pw.field.kind === 'checkbox'"
        type="button"
        role="checkbox"
        :aria-checked="checked(pw.field)"
        :aria-label="pw.field.name"
        class="flex size-full items-center justify-center bg-transparent text-black focus-visible:outline-2 focus-visible:outline-primary"
        :class="isFill && !pw.field.readOnly ? 'cursor-pointer' : 'pointer-events-none'"
        @click="isFill && !pw.field.readOnly && editor.setValue(pw.field.id, !checked(pw.field))"
      >
        <UIcon
          v-if="checked(pw.field)"
          name="i-lucide-check"
          class="size-[85%]"
        />
      </button>
      <button
        v-else-if="pw.field.kind === 'radio'"
        type="button"
        role="radio"
        :aria-checked="radioOn(pw.field, pw.widgetIndex)"
        :aria-label="`${pw.field.name}: ${pw.field.widgets[pw.widgetIndex]?.exportValue}`"
        class="flex size-full items-center justify-center rounded-full bg-transparent focus-visible:outline-2 focus-visible:outline-primary"
        :class="isFill && !pw.field.readOnly ? 'cursor-pointer' : 'pointer-events-none'"
        @click="isFill && !pw.field.readOnly && editor.setValue(pw.field.id, pw.field.widgets[pw.widgetIndex]?.exportValue ?? '')"
      >
        <span
          v-if="radioOn(pw.field, pw.widgetIndex)"
          class="size-1/2 rounded-full bg-black"
        />
      </button>

      <!-- maniglie -->
      <template v-if="isSelect && selectedFieldId === pw.field.id">
        <span
          v-for="h in handles"
          :key="h.h"
          class="absolute z-10 size-2 -translate-x-1/2 -translate-y-1/2 border border-primary bg-white"
          :style="{ ...h.style, cursor: h.cursor }"
          @pointerdown="startDrag($event, pw.field, pw.widgetIndex, h.h)"
        />
      </template>
    </div>

    <!-- guide di allineamento -->
    <template v-if="drag?.moved">
      <div
        v-for="x in guides.x"
        :key="`gx${x}`"
        class="pointer-events-none absolute inset-y-0 w-px bg-error"
        :style="{ left: `${x * scale}px` }"
      />
      <div
        v-for="y in guides.y"
        :key="`gy${y}`"
        class="pointer-events-none absolute inset-x-0 h-px bg-error"
        :style="{ top: `${(pageHeight - y) * scale}px` }"
      />
    </template>

    <!-- disegno -->
    <div
      v-if="tool === 'draw'"
      class="pointer-events-auto absolute inset-0 cursor-crosshair"
      @pointerdown="drawStart"
      @pointermove="drawMove"
      @pointerup="drawEnd"
    >
      <div
        v-if="drawBox"
        class="absolute border border-primary bg-primary/15"
        :style="drawBox"
      />
    </div>
  </div>
</template>
