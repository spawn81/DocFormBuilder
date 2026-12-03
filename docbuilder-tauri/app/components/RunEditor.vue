<script setup lang="ts">
import type { StyleAttrs, StyleSpan, TextRun } from '#shared/types/doc'
import { colorFromHex, cssColor, hexColor, parseCssColor, segments, styledChars, toSpans } from '~/utils/richText'
import type { StyledChar } from '~/utils/richText'

// Modifica sul posto di una riga di testo, con grassetto, corsivo, corpo e colore per parti della riga.
const props = defineProps<{ run: TextRun, text: string, styles: StyleSpan[], boxStyle: Record<string, string | undefined> }>()
const emit = defineEmits<{ commit: [value: { text: string, styles: StyleSpan[] }], cancel: [] }>()

const root = ref<HTMLElement | null>(null)
const area = ref<HTMLElement | null>(null)
const baseColor = computed(() => props.run.color ?? [0, 0, 0])
const pos = computed(() => ({ left: props.boxStyle.left, top: props.boxStyle.top }))
const areaStyle = computed(() => {
  const { left: _l, top: _t, ...rest } = props.boxStyle
  return { ...rest, color: cssColor(baseColor.value), width: 'max-content', whiteSpace: 'pre' as const }
})
const state = reactive({ bold: false, italic: false })
let saved: Range | null = null

const colorNames = computed<Record<string, string>>(() => ({
  original: t('runeditor.color_original'),
  black: t('runeditor.color_black'),
  red: t('runeditor.color_red'),
  orange: t('runeditor.color_orange'),
  green: t('runeditor.color_green'),
  blue: t('runeditor.color_blue')
}))
const palette: { id: string, color: [number, number, number] | null }[] = [
  { id: 'original', color: null },
  { id: 'black', color: [0, 0, 0] },
  { id: 'red', color: [0.8, 0.1, 0.1] },
  { id: 'orange', color: [0.9, 0.5, 0] },
  { id: 'green', color: [0.1, 0.5, 0.2] },
  { id: 'blue', color: [0.1, 0.25, 0.8] }
]

function applyStyle(el: HTMLElement, st: StyleAttrs) {
  if (st.bold !== undefined) el.style.fontWeight = st.bold ? '700' : '400'
  if (st.italic !== undefined) el.style.fontStyle = st.italic ? 'italic' : 'normal'
  if (st.scale !== undefined) el.style.fontSize = `${st.scale}em`
  if (st.color !== undefined) el.style.color = cssColor(st.color)
}

function build() {
  const frag = document.createDocumentFragment()
  for (const seg of segments(styledChars(props.text, props.styles))) {
    const span = document.createElement('span')
    span.textContent = seg.text
    applyStyle(span, seg.style)
    frag.append(span)
  }
  area.value?.replaceChildren(frag)
}

const isBold = (w: string) => w === 'bold' || Number(w) >= 600

/** Legge dal contenuto modificabile il testo e lo stile di ogni carattere, rispetto alla riga originale. */
function read(): { text: string, styles: StyleSpan[] } {
  const el = area.value!
  const base = getComputedStyle(el)
  const baseBold = isBold(base.fontWeight)
  const baseItalic = base.fontStyle !== 'normal'
  const baseSize = parseFloat(base.fontSize)
  const chars: StyledChar[] = []
  const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT)
  for (let n = walker.nextNode(); n; n = walker.nextNode()) {
    const cs = getComputedStyle((n as Text).parentElement!)
    const style: StyleAttrs = {}
    const bold = isBold(cs.fontWeight)
    if (bold !== baseBold) style.bold = bold
    const italic = cs.fontStyle !== 'normal'
    if (italic !== baseItalic) style.italic = italic
    const ratio = parseFloat(cs.fontSize) / baseSize
    if (Math.abs(ratio - 1) > 0.02) style.scale = Math.round(ratio * 100) / 100
    if (cs.color !== base.color) {
      const c = parseCssColor(cs.color)
      if (c) style.color = c
    }
    for (const ch of Array.from((n as Text).data.replace(/[\r\n]/g, ''))) chars.push({ ch, style })
  }
  return toSpans(chars)
}

function commit() {
  emit('commit', read())
}

function refreshState() {
  if (document.activeElement !== area.value || !area.value?.contains(document.getSelection()?.anchorNode ?? null)) return
  state.bold = document.queryCommandState('bold')
  state.italic = document.queryCommandState('italic')
  const r = document.getSelection()?.rangeCount ? document.getSelection()!.getRangeAt(0) : null
  if (r) saved = r.cloneRange()
}

/** Rimette la selezione di prima: serve solo dopo il selettore di colore, che prende il focus. */
function restore() {
  area.value?.focus()
  const sel = document.getSelection()
  if (saved && sel) {
    sel.removeAllRanges()
    sel.addRange(saved)
  }
}

function exec(command: string, value?: string) {
  document.execCommand('styleWithCSS', false, 'true')
  document.execCommand(command, false, value)
  refreshState()
}

/** Cambia il corpo del testo selezionato (o di tutta la riga se non c'è selezione). */
function resize(factor: number) {
  const sel = document.getSelection()
  if (!sel || sel.isCollapsed) document.execCommand('selectAll')
  const anchor = document.getSelection()?.anchorNode
  const el = anchor instanceof Element ? anchor : anchor?.parentElement
  const px = parseFloat(getComputedStyle(el ?? area.value!).fontSize) * factor
  document.execCommand('styleWithCSS', false, 'true')
  document.execCommand('fontSize', false, '7')
  for (const e of area.value!.querySelectorAll<HTMLElement>('[style*="xxx-large"], font[size="7"]')) {
    e.style.fontSize = `${Math.round(px * 100) / 100}px`
    e.removeAttribute('size')
  }
  refreshState()
}

function setColor(c: number[] | null) {
  const sel = document.getSelection()
  if (!sel || sel.isCollapsed) document.execCommand('selectAll')
  exec('foreColor', hexColor(c ?? baseColor.value))
}

function customColor(e: Event) {
  const c = colorFromHex((e.target as HTMLInputElement).value)
  restore()
  if (c) setColor(c)
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Enter') {
    e.preventDefault()
    commit()
  } else if (e.key === 'Escape') {
    e.preventDefault()
    emit('cancel')
  }
}

function onPaste(e: ClipboardEvent) {
  e.preventDefault()
  const text = (e.clipboardData?.getData('text/plain') ?? '').replace(/\s*[\r\n]+\s*/g, ' ')
  document.execCommand('insertText', false, text)
}

function outside(e: PointerEvent) {
  if (root.value && !root.value.contains(e.target as Node)) commit()
}

onMounted(() => {
  build()
  area.value?.focus()
  document.execCommand('selectAll')
  document.addEventListener('pointerdown', outside, true)
  document.addEventListener('selectionchange', refreshState)
})
onBeforeUnmount(() => {
  document.removeEventListener('pointerdown', outside, true)
  document.removeEventListener('selectionchange', refreshState)
})
</script>

<template>
  <div
    ref="root"
    class="pointer-events-auto absolute z-20"
    :style="pos"
  >
    <div
      class="absolute bottom-full mb-1 flex items-center gap-1 rounded-md border border-default bg-default p-1 shadow-md"
      role="toolbar"
      :aria-label="t('runeditor.toolbar')"
      @mousedown.prevent
    >
      <UButton
        icon="i-lucide-bold"
        size="xs"
        color="neutral"
        :variant="state.bold ? 'solid' : 'ghost'"
        :aria-label="t('runeditor.bold')"
        :aria-pressed="state.bold"
        @click="exec('bold')"
      />
      <UButton
        icon="i-lucide-italic"
        size="xs"
        color="neutral"
        :variant="state.italic ? 'solid' : 'ghost'"
        :aria-label="t('runeditor.italic')"
        :aria-pressed="state.italic"
        @click="exec('italic')"
      />
      <UButton
        icon="i-lucide-a-arrow-down"
        size="xs"
        color="neutral"
        variant="ghost"
        :aria-label="t('runeditor.smaller')"
        @click="resize(1 / 1.15)"
      />
      <UButton
        icon="i-lucide-a-arrow-up"
        size="xs"
        color="neutral"
        variant="ghost"
        :aria-label="t('runeditor.larger')"
        @click="resize(1.15)"
      />
      <span class="mx-0.5 h-4 w-px bg-border" />
      <button
        v-for="p in palette"
        :key="p.id"
        type="button"
        class="size-5 rounded-full border border-default outline-none focus-visible:ring-2 focus-visible:ring-primary"
        :class="p.color ? '' : 'bg-muted'"
        :style="p.color ? { backgroundColor: cssColor(p.color) } : undefined"
        :title="colorNames[p.id]"
        :aria-label="colorNames[p.id]"
        @click="setColor(p.color)"
      />
      <input
        type="color"
        class="size-5 cursor-pointer rounded border-0 bg-transparent p-0"
        :value="hexColor(baseColor)"
        :title="t('runeditor.color_custom')"
        :aria-label="t('runeditor.color_custom')"
        @input="customColor"
      >
    </div>
    <div
      ref="area"
      contenteditable="true"
      role="textbox"
      class="rounded-[2px] bg-white text-black outline-2 outline-primary"
      :style="areaStyle"
      :aria-label="t('textlayer.testo_della_riga')"
      @keydown="onKey"
      @paste="onPaste"
    />
  </div>
</template>
