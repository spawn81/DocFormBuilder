<script setup lang="ts">
const editor = useEditor()
const scroller = ref<HTMLElement | null>(null)
const box = reactive({ w: 0, h: 0 })
const scrollTop = ref(0)
const GAP = 16
const PAD = 24

const total = computed(() => editor.info.value?.pages ?? 0)
const scale = computed(() => editor.scale(box.w, box.h, editor.currentPage.value))
watch(scale, (v) => {
  editor.pageScaleNow.value = v
}, { immediate: true })

const tops = computed(() => {
  const t: number[] = []
  let y = PAD
  for (const s of editor.pageSizes.value) {
    t.push(y)
    y += s.h * scale.value + GAP
  }
  return t
})
const contentHeight = computed(() => {
  const last = editor.pageSizes.value.at(-1)
  return last ? tops.value.at(-1)! + last.h * scale.value + PAD : 0
})
const contentWidth = computed(() => Math.max(0, ...editor.pageSizes.value.map(s => s.w * scale.value)) + PAD * 2)

const active = computed(() => {
  const set = new Set<number>()
  const from = scrollTop.value - 1500
  const to = scrollTop.value + box.h + 1500
  editor.pageSizes.value.forEach((s, i) => {
    const top = tops.value[i]!
    if (top + s.h * scale.value >= from && top <= to) set.add(i + 1)
  })
  return set
})

function updateCurrent() {
  const probe = scrollTop.value + box.h * 0.3
  let cur = 1
  for (let i = 0; i < tops.value.length; i++) if (tops.value[i]! <= probe) cur = i + 1
  if (cur !== editor.currentPage.value) editor.currentPage.value = cur
}

let raf = 0
function onScroll() {
  if (raf) return
  raf = requestAnimationFrame(() => {
    raf = 0
    scrollTop.value = scroller.value?.scrollTop ?? 0
    updateCurrent()
  })
}

let ro: ResizeObserver | undefined
onMounted(() => {
  ro = new ResizeObserver(([e]) => {
    if (!e) return
    box.w = e.contentRect.width
    box.h = e.contentRect.height
  })
  if (scroller.value) ro.observe(scroller.value)
})
onBeforeUnmount(() => {
  ro?.disconnect()
  cancelAnimationFrame(raf)
})

watch(() => editor.scrollRequest.value, async (r) => {
  await nextTick()
  const top = tops.value[r.page - 1]
  if (top !== undefined && scroller.value) scroller.value.scrollTo({ top: top - 12 })
})

// mantiene la posizione relativa quando cambia lo zoom (non durante la prima misura della finestra)
let prevMeasured = false
watch(scale, (n, o) => {
  const skip = !prevMeasured
  prevMeasured = box.w > 0
  if (skip || !scroller.value || !o) return
  scroller.value.scrollTop = (scroller.value.scrollTop + box.h / 2) * (n / o) - box.h / 2
}, { immediate: true })

// torna in cima solo aprendo un altro file, non quando l'anteprima sostituisce il PDF
watch(() => editor.info.value?.path, () => {
  scroller.value?.scrollTo({ top: 0 })
  scrollTop.value = 0
})

function onBackground(e: PointerEvent) {
  if (e.target === e.currentTarget || (e.target as HTMLElement).dataset.slot !== undefined) {
    editor.selectedFieldId.value = null
    editor.selectedRun.value = null
  }
}
</script>

<template>
  <div
    ref="scroller"
    class="relative min-h-0 flex-1 overflow-auto bg-muted"
    @scroll.passive="onScroll"
  >
    <div
      class="relative mx-auto"
      :style="{ width: `${Math.max(contentWidth, box.w)}px`, height: `${contentHeight}px` }"
      @pointerdown="onBackground"
    >
      <div
        v-for="p in total"
        :key="p"
        :data-slot="p"
        class="absolute"
        :style="{
          top: `${tops[p - 1]}px`,
          left: `${Math.max(contentWidth, box.w) / 2 - (editor.pageSizes.value[p - 1]?.w ?? 0) * scale / 2}px`
        }"
      >
        <PageView
          :page="p"
          :scale="scale"
          :active="active.has(p)"
        />
      </div>
    </div>
  </div>
</template>
