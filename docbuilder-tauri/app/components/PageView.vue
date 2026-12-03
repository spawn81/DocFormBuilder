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
  // pagine aggiunte di recente: esistono nell'anteprima solo dopo il suo aggiornamento
  if (!pdf || !el || !props.active || props.page > pdf.numPages) return
  const mine = ++token
  task?.cancel()
  try {
    const lib = await loadPdfjs()
    const p = await pdf.getPage(props.page)
    if (mine !== token) return
    const dpr = window.devicePixelRatio || 1
    const vp = p.getViewport({ scale: props.scale })
    // si disegna fuori schermo e poi si copia: nessun lampeggio quando l'anteprima si aggiorna
    const off = document.createElement('canvas')
    off.width = Math.floor(vp.width * dpr)
    off.height = Math.floor(vp.height * dpr)
    task = p.render({
      canvas: off,
      viewport: vp,
      transform: dpr !== 1 ? [dpr, 0, 0, dpr, 0, 0] : undefined,
      annotationMode: lib.AnnotationMode.DISABLE
    })
    await task.promise
    if (mine !== token) return
    el.width = off.width
    el.height = off.height
    el.getContext('2d')?.drawImage(off, 0, 0)
    rendered.value = true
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
      <SelectionLayer
        :page="page"
        :scale="scale"
        :page-height="size.h"
      />
      <ContentLayer
        :page="page"
        :scale="scale"
        :page-height="size.h"
      />
      <TextLayer
        :page="page"
        :scale="scale"
        :page-height="size.h"
      />
      <ItemLayer
        :page="page"
        :scale="scale"
        :page-width="size.w"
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
