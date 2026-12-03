<script setup lang="ts">
import type { ContentPath, Rect, TextRun } from '#shared/types/doc'
import { moveRect } from '~/utils/geometry'
import { pathKey, runBounds, runKey } from '~/utils/selection'

// Righe di testo e tracciati del PDF originale: si possono selezionare e spostare, non modificare.
const props = defineProps<{ page: number, scale: number, pageHeight: number }>()
const editor = useEditor()
const key = computed(() => editor.keyAt(props.page))
const active = computed(() => editor.tool.value === 'select')

watch([active, key], () => {
  if (!active.value) return
  editor.loadRuns(key.value)
  editor.loadPaths(key.value)
}, { immediate: true })

const runs = computed(() => (editor.runs.value.get(key.value) ?? []).filter(r => !editor.contentDeleted.value.has(runKey(key.value, r.index))))
const paths = computed(() => (editor.paths.value.get(key.value) ?? []).filter(p => !editor.contentDeleted.value.has(pathKey(key.value, p.index))))
const pageArea = computed(() => {
  const spec = editor.pageList.value.find(p => p.key === key.value)
  return spec ? spec.width * spec.height : 0
})

/** Riquadro attuale: posizione originale più lo spostamento già fatto e quello in corso. */
function now(k: string, base: Rect): Rect {
  const o = editor.contentOffsets.value.get(k)
  let r = o ? moveRect(base, o.dx, o.dy) : base
  const g = editor.groupDrag.value
  if (g && editor.group.value.has(k)) r = moveRect(r, g.dx, g.dy)
  return r
}

const runRect = (r: TextRun) => now(runKey(key.value, r.index), runBounds(r))
const pathRect = (p: ContentPath) => now(pathKey(key.value, p.index), p.rect)
const selectedRun = (r: TextRun) => editor.group.value.has(runKey(key.value, r.index))
const selectedPath = (p: ContentPath) => editor.group.value.has(pathKey(key.value, p.index))

function runStyle(r: TextRun) {
  const b = runRect(r)
  const k = props.scale
  return { left: `${b[0] * k}px`, top: `${(props.pageHeight - b[3]) * k}px`, width: `${(b[2] - b[0]) * k}px`, height: `${(b[3] - b[1]) * k}px` }
}

// Una figura piena grande quanto metà pagina (uno sfondo) coprirebbe tutto: si prende solo con il rettangolo.
const clickable = (p: ContentPath) => !p.filled || p.kind === 'image' || (p.rect[2] - p.rect[0]) * (p.rect[3] - p.rect[1]) < pageArea.value * 0.5

function svgBox(p: ContentPath) {
  const b = pathRect(p)
  const k = props.scale
  return { x: b[0] * k, y: (props.pageHeight - b[3]) * k, w: Math.max((b[2] - b[0]) * k, 0), h: Math.max((b[3] - b[1]) * k, 0) }
}

function down(e: PointerEvent, k: string) {
  if (e.button !== 0) return
  e.preventDefault()
  e.stopPropagation()
  if (e.shiftKey || e.metaKey || e.ctrlKey) {
    editor.toggleSelect(k)
    return
  }
  if (!editor.group.value.has(k)) editor.selectContent(k)
  editor.beginGroupDrag(e, props.scale)
}
</script>

<template>
  <div
    v-if="active"
    class="pointer-events-none absolute inset-0 overflow-hidden"
  >
    <svg class="pointer-events-none absolute inset-0 size-full overflow-visible">
      <template
        v-for="p in paths"
        :key="`p${p.index}`"
      >
        <template v-if="clickable(p)">
          <line
            v-if="p.kind === 'line'"
            :x1="svgBox(p).x"
            :y1="svgBox(p).y"
            :x2="svgBox(p).x + svgBox(p).w"
            :y2="svgBox(p).y + svgBox(p).h"
            stroke-width="8"
            stroke-linecap="round"
            class="stroke-transparent hover:stroke-primary/30"
            style="pointer-events: stroke"
            @pointerdown="down($event, pathKey(key, p.index))"
          />
          <rect
            v-else
            :x="svgBox(p).x"
            :y="svgBox(p).y"
            :width="Math.max(svgBox(p).w, 1)"
            :height="Math.max(svgBox(p).h, 1)"
            stroke-width="8"
            class="fill-transparent stroke-transparent hover:stroke-primary/30"
            :style="{ pointerEvents: p.filled ? 'all' : 'stroke' }"
            @pointerdown="down($event, pathKey(key, p.index))"
          />
        </template>
        <rect
          v-if="selectedPath(p)"
          :x="svgBox(p).x - 1"
          :y="svgBox(p).y - 1"
          :width="Math.max(svgBox(p).w, 0) + 2"
          :height="Math.max(svgBox(p).h, 0) + 2"
          stroke-width="2"
          class="pointer-events-none fill-none stroke-primary"
        />
      </template>
    </svg>
    <div
      v-for="r in runs"
      :key="`r${r.index}`"
      class="pointer-events-auto absolute box-border cursor-move rounded-[2px] hover:outline-1 hover:outline-primary/60"
      :class="selectedRun(r) ? 'outline-2 outline-primary' : ''"
      :style="runStyle(r)"
      :title="r.text"
      @pointerdown="down($event, runKey(key, r.index))"
    />
  </div>
</template>
