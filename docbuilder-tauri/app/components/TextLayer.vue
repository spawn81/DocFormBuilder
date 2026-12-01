<script setup lang="ts">
import type { TextRun } from '#shared/types/doc'
import { fontStyleOf } from '~/utils/geometry'

const props = defineProps<{ page: number, scale: number, pageHeight: number }>()
const editor = useEditor()
const { tool, selectedRun } = editor

const runs = computed(() => editor.runs.value.get(props.page) ?? [])
const hasEdits = computed(() => [...editor.textEdits.value.values()].some(e => e.page === props.page))

watch(() => [tool.value, hasEdits.value], () => {
  if (tool.value === 'text' || hasEdits.value) editor.loadRuns(props.page)
}, { immediate: true })

const NARROW = 0.82

function geometry(r: TextRun) {
  const k = props.scale
  const st = fontStyleOf(r.baseFont)
  const px = r.size * k
  return {
    left: r.x * k,
    top: (props.pageHeight - r.y - r.size * 0.9) * k,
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
  const e = editor.textEdits.value.get(`${props.page}:${r.index}`)
  return !!e && e.text !== r.text
}

const warned = computed(() => edited.value.filter(r => warning(r)))

const editing = computed(() => (selectedRun.value && selectedRun.value.page === props.page ? runs.value.find(r => r.index === selectedRun.value!.run) ?? null : null))
const draft = ref('')
const input = ref<HTMLInputElement | null>(null)

watch(editing, async (r) => {
  if (!r) return
  draft.value = editor.effectiveRunText(props.page, r.index)
  await nextTick()
  input.value?.focus()
  input.value?.select()
})

function open(r: TextRun) {
  if (tool.value !== 'text') return
  editor.selectedFieldId.value = null
  selectedRun.value = { page: props.page, run: r.index }
}

function commit() {
  const r = editing.value
  if (!r) return
  editor.setRunText(props.page, r.index, draft.value)
  selectedRun.value = null
}

function cancel() {
  selectedRun.value = null
}

function warning(r: TextRun) {
  const c = editor.checks.value.get(`${props.page}:${r.index}`)
  if (!c) return null
  if (!c.ok) return { level: 'error', text: c.error ?? 'Modifica non applicabile.' }
  const parts = []
  if (c.usedFallback) parts.push('Alcuni caratteri usano un font sostitutivo.')
  if (c.overflow) parts.push('Il testo è più largo dell\'originale e può sovrapporsi al contenuto vicino.')
  return parts.length ? { level: 'warning', text: parts.join(' ') } : null
}
</script>

<template>
  <div class="pointer-events-none absolute inset-0 overflow-hidden">
    <!-- anteprima delle righe modificate: copre il testo originale -->
    <div
      v-for="r in edited"
      :key="`e${r.index}`"
      class="pointer-events-none absolute bg-white whitespace-pre text-black"
      :style="runStyle(r, editor.effectiveRunText(page, r.index))"
    >
      {{ editor.effectiveRunText(page, r.index) }}
    </div>

    <template v-if="tool === 'text'">
      <button
        v-for="r in runs"
        :key="r.index"
        type="button"
        class="pointer-events-auto absolute cursor-text rounded-[2px] outline-1 outline-transparent hover:bg-primary/10 hover:outline-primary/60 focus-visible:outline-2 focus-visible:outline-primary"
        :class="isEdited(r) ? 'outline-primary/50' : ''"
        :style="{ left: `${geometry(r).left}px`, top: `${geometry(r).top}px`, width: `${geometry(r).width}px`, height: `${geometry(r).height}px` }"
        :aria-label="`Modifica il testo: ${editor.effectiveRunText(page, r.index)}`"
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
        <UIcon
          :name="warning(r)!.level === 'error' ? 'i-lucide-circle-alert' : 'i-lucide-triangle-alert'"
          class="size-4"
          :class="warning(r)!.level === 'error' ? 'text-error' : 'text-warning'"
        />
      </UTooltip>
    </div>

    <!-- editor sul posto -->
    <input
      v-if="editing"
      ref="input"
      v-model="draft"
      class="pointer-events-auto absolute z-20 rounded-[2px] bg-white whitespace-pre text-black outline-2 outline-primary"
      :style="{ ...runStyle(editing, draft), width: `${Math.max(geometry(editing).width, draft.length * geometry(editing).px * 0.5) / (geometry(editing).style.narrow ? NARROW : 1)}px` }"
      aria-label="Testo della riga"
      @keydown.enter.prevent="commit"
      @keydown.esc.prevent="cancel"
      @blur="commit"
    >
  </div>
</template>
