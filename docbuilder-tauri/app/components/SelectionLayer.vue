<script setup lang="ts">
import type { Rect } from '#shared/types/doc'

const props = defineProps<{ page: number, scale: number, pageHeight: number }>()
const editor = useEditor()
const active = computed(() => editor.tool.value === 'select')

// rettangolo di selezione trascinato sullo sfondo della pagina (coordinate PDF)
const box = ref<{ x: number, y: number, x2: number, y2: number } | null>(null)
let additive = false

function point(e: PointerEvent) {
  const el = (e.currentTarget as HTMLElement).getBoundingClientRect()
  return { x: (e.clientX - el.left) / props.scale, y: props.pageHeight - (e.clientY - el.top) / props.scale }
}

function start(e: PointerEvent) {
  if (e.button !== 0) return
  const p = point(e)
  additive = e.shiftKey || e.metaKey || e.ctrlKey
  box.value = { x: p.x, y: p.y, x2: p.x, y2: p.y }
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}

function move(e: PointerEvent) {
  if (!box.value) return
  const p = point(e)
  box.value = { ...box.value, x2: p.x, y2: p.y }
}

function end() {
  const b = box.value
  box.value = null
  if (!b) return
  const small = Math.hypot((b.x2 - b.x) * props.scale, (b.y2 - b.y) * props.scale) < 4
  if (small) {
    // un clic sullo sfondo toglie la selezione
    if (!additive) editor.clearSelection()
    return
  }
  const r: Rect = [Math.min(b.x, b.x2), Math.min(b.y, b.y2), Math.max(b.x, b.x2), Math.max(b.y, b.y2)]
  editor.selectInRect(props.page, r, additive)
}

const style = computed(() => {
  const b = box.value
  if (!b) return null
  const k = props.scale
  return { left: `${Math.min(b.x, b.x2) * k}px`, top: `${(props.pageHeight - Math.max(b.y, b.y2)) * k}px`, width: `${Math.abs(b.x2 - b.x) * k}px`, height: `${Math.abs(b.y2 - b.y) * k}px` }
})
</script>

<template>
  <div
    v-if="active"
    class="absolute inset-0"
    @pointerdown="start"
    @pointermove="move"
    @pointerup="end"
    @pointercancel="box = null"
  >
    <div
      v-if="style"
      class="pointer-events-none absolute border border-primary bg-primary/10"
      :style="style"
    />
  </div>
</template>
