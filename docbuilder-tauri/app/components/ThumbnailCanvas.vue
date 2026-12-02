<script setup lang="ts">
import { loadPdfjs } from '~/utils/pdfjs'

const props = defineProps<{ page: number, selected: boolean }>()
const editor = useEditor()
const WIDTH = 124

const root = ref<HTMLElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)
const visible = ref(false)
const done = ref(false)
const size = computed(() => editor.pageSizes.value[props.page - 1] ?? { w: 595, h: 842 })
const height = computed(() => Math.round(WIDTH * size.value.h / size.value.w))

let observer: IntersectionObserver | undefined
onMounted(() => {
  observer = new IntersectionObserver(([e]) => {
    if (e?.isIntersecting) {
      visible.value = true
      observer?.disconnect()
    }
  }, { rootMargin: '200px' })
  if (root.value) observer.observe(root.value)
})
onBeforeUnmount(() => observer?.disconnect())

watch([visible, () => editor.pdf.value, () => props.page], async () => {
  const pdf = editor.pdf.value
  const el = canvas.value
  if (!visible.value || !pdf || !el || props.page > pdf.numPages) return
  const lib = await loadPdfjs()
  const p = await pdf.getPage(props.page)
  const dpr = window.devicePixelRatio || 1
  const vp = p.getViewport({ scale: (WIDTH * dpr) / p.getViewport({ scale: 1 }).width })
  el.width = Math.floor(vp.width)
  el.height = Math.floor(vp.height)
  await p.render({ canvas: el, viewport: vp, annotationMode: lib.AnnotationMode.DISABLE }).promise
  done.value = true
}, { immediate: true })
</script>

<template>
  <div
    ref="root"
    class="pdf-page relative overflow-hidden"
    :class="selected ? 'ring-2 ring-primary' : 'group-hover:ring-1 group-hover:ring-accented'"
    :style="{ width: `${WIDTH}px`, height: `${height}px` }"
  >
    <canvas
      ref="canvas"
      class="size-full"
      :class="done ? 'opacity-100' : 'opacity-0'"
    />
  </div>
</template>
