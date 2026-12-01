<script setup lang="ts">
import type { RenderTask } from 'pdfjs-dist'
import { loadPdfjs } from '~/utils/pdfjs'

const props = defineProps<{ page: number, scale: number, active: boolean }>()
const editor = useEditor()

const canvas = ref<HTMLCanvasElement | null>(null)
const rendered = ref(false)
const size = computed(() => editor.pageSizes.value[props.page - 1] ?? { w: 595, h: 842 })
const width = computed(() => size.value.w * props.scale)
const height = computed(() => size.value.h * props.scale)

let task: RenderTask | null = null
let timer: ReturnType<typeof setTimeout> | undefined
let token = 0

async function render() {
  const pdf = editor.pdf.value
  const el = canvas.value
  if (!pdf || !el || !props.active) return
  const mine = ++token
  task?.cancel()
  try {
    const lib = await loadPdfjs()
    const p = await pdf.getPage(props.page)
    if (mine !== token) return
    const dpr = window.devicePixelRatio || 1
    const vp = p.getViewport({ scale: props.scale })
    el.width = Math.floor(vp.width * dpr)
    el.height = Math.floor(vp.height * dpr)
    task = p.render({
      canvas: el,
      viewport: vp,
      transform: dpr !== 1 ? [dpr, 0, 0, dpr, 0, 0] : undefined,
      annotationMode: lib.AnnotationMode.DISABLE
    })
    await task.promise
    if (mine === token) rendered.value = true
  } catch (e) {
    if ((e as Error)?.name !== 'RenderingCancelledException') console.error(e)
  }
}

watch(() => [props.scale, props.active, editor.pdf.value, props.page], () => {
  clearTimeout(timer)
  timer = setTimeout(render, 60)
}, { immediate: true })

watch(() => props.active, (a) => {
  if (!a) {
    token++
    task?.cancel()
    rendered.value = false
    const el = canvas.value
    if (el) {
      el.width = 1
      el.height = 1
    }
  }
})

onBeforeUnmount(() => {
  token++
  task?.cancel()
  clearTimeout(timer)
})
</script>

<template>
  <div
    class="pdf-page relative shrink-0"
    :data-page="page"
    :style="{ width: `${width}px`, height: `${height}px` }"
  >
    <canvas
      ref="canvas"
      class="absolute inset-0 size-full"
      :class="rendered ? 'opacity-100' : 'opacity-0'"
    />
    <template v-if="active">
      <TextLayer
        :page="page"
        :scale="scale"
        :page-height="size.h"
      />
      <FieldLayer
        :page="page"
        :scale="scale"
        :page-width="size.w"
        :page-height="size.h"
      />
    </template>
  </div>
</template>
