<script setup lang="ts">
import type { StyleSpan, TextRun } from '#shared/types/doc'
import { fontStyleOf } from '~/utils/geometry'

const props = defineProps<{ page: number, scale: number, pageHeight: number }>()
const editor = useEditor()
/** posizione sullo schermo → chiave stabile della pagina, usata nei dati */
const key = computed(() => editor.keyAt(props.page))
const { tool, selectedRun, editingRun } = editor

const runs = computed(() => (editor.runs.value.get(key.value) ?? []).filter(r => !r.symbol && !editor.contentDeleted.value.has(`r:${key.value}:${r.index}`)))
const hasEdits = computed(() => [...editor.textEdits.value.values()].some(e => e.page === key.value))

watch(() => [tool.value, hasEdits.value], () => {
  if (tool.value === 'text' || hasEdits.value) editor.loadRuns(key.value)
}, { immediate: true })

const NARROW = 0.82

function geometry(r: TextRun) {
  const k = props.scale
  const st = fontStyleOf(r.baseFont)
  const px = r.size * k
  const off = editor.contentOffsets.value.get(`r:${key.value}:${r.index}`) ?? { dx: 0, dy: 0 }
  return {
    left: (r.x + off.dx) * k,
    top: (props.pageHeight - (r.y + off.dy) - r.size * 0.9) * k,
    width: Math.max(r.width * k, 8),
    height: r.size * 1.15 * k,
    px,
    style: st
  }
}

function runStyle(r: TextRun, text: string) {
  const g = geometry(r)
  const scaleX = g.style.narrow ? NARROW : 1
  return {
    left: `${g.left}px`,
    top: `${g.top}px`,
    minWidth: `${g.width}px`,
    height: `${g.height}px`,
    fontFamily: g.style.family,
    fontWeight: g.style.bold ? '700' : '400',
    fontStyle: g.style.italic ? 'italic' : 'normal',
    fontSize: `${g.px}px`,
    lineHeight: `${g.height}px`,
    transform: scaleX !== 1 ? `scaleX(${scaleX})` : undefined,
    transformOrigin: 'left center',
    ...(text ? {} : {})
  }
}

const edited = computed(() => runs.value.filter(r => isEdited(r)))
const isEdited = (r: TextRun) => {
  const e = editor.textEdits.value.get(`${key.value}:${r.index}`)
  return !!e && e.text !== r.text
}

const warned = computed(() => edited.value.filter(r => warning(r)))

const editing = computed(() => (editingRun.value && editingRun.value.page === key.value ? runs.value.find(r => r.index === editingRun.value!.run) ?? null : null))
function open(r: TextRun) {
  if (tool.value !== 'text') return
  editor.selectedFieldId.value = null
  editor.selectedItemId.value = null
  selectedRun.value = { page: key.value, run: r.index }
  editingRun.value = { page: key.value, run: r.index }
}

function commit(value: { text: string, styles: StyleSpan[] }) {
  const r = editing.value
  if (!r) return
  const cur = editor.textEdits.value.get(`${key.value}:${r.index}`)
  const same = value.text === editor.effectiveRunText(key.value, r.index) && JSON.stringify(value.styles) === JSON.stringify(cur?.styles ?? [])
  if (!same) editor.setRunText(key.value, r.index, value.text, cur?.fitTo, value.styles)
  editingRun.value = null
}
function cancel() {
  editingRun.value = null
}

function select(r: TextRun) {
  editor.selectedFieldId.value = null
  selectedRun.value = { page: key.value, run: r.index }
}

function warning(r: TextRun) {
  const c = editor.checks.value.get(`${key.value}:${r.index}`)
  if (!c) return null
  if (!c.ok) return { level: 'error', text: c.error ?? t('textlayer.not_applicable') }
  const parts = []
  if (c.usedFallback) parts.push(t('textlayer.warn_fallback'))
  const a = editor.activeCollisions(key.value, r.index)
  if (a?.items.length && !a.resolved) parts.push(t('run.collision_title'))
  return parts.length ? { level: 'warning', text: parts.join(' ') } : null
}
</script>

<template>
  <div class="pointer-events-none absolute inset-0 overflow-hidden">
    <template v-if="tool === 'text'">
      <button
        v-for="r in runs"
        :key="r.index"
        type="button"
        class="pointer-events-auto absolute cursor-text rounded-[2px] outline-1 outline-transparent hover:bg-primary/10 hover:outline-primary/60 focus-visible:outline-2 focus-visible:outline-primary"
        :class="isEdited(r) ? 'outline-primary/50' : ''"
        :style="{ left: `${geometry(r).left}px`, top: `${geometry(r).top}px`, width: `${geometry(r).width}px`, height: `${geometry(r).height}px` }"
        :aria-label="t('textlayer.edit', { text: editor.effectiveRunText(key, r.index) })"
        @click.stop="open(r)"
      />
    </template>

    <!-- indicatori di avviso -->
    <div
      v-for="r in warned"
      :key="`w${r.index}`"
      class="pointer-events-auto absolute"
      :style="{ left: `${Math.max(0, geometry(r).left - 18)}px`, top: `${geometry(r).top}px` }"
    >
      <UTooltip :text="warning(r)!.text">
        <button
          type="button"
          class="rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-primary"
          :aria-label="warning(r)!.text"
          @click.stop="select(r)"
        >
          <UIcon
            :name="warning(r)!.level === 'error' ? 'i-lucide-circle-alert' : 'i-lucide-triangle-alert'"
            class="size-4"
            :class="warning(r)!.level === 'error' ? 'text-error' : 'text-warning'"
          />
        </button>
      </UTooltip>
    </div>

    <!-- editor sul posto -->
    <RunEditor
      v-if="editing"
      :key="`${key}:${editing.index}`"
      :run="editing"
      :text="editor.effectiveRunText(key, editing.index)"
      :styles="editor.effectiveRunStyles(key, editing.index)"
      :box-style="{ ...runStyle(editing, ''), width: undefined, minWidth: `${geometry(editing).width}px` }"
      @commit="commit"
      @cancel="cancel"
    />
  </div>
</template>
