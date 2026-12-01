<script setup lang="ts">
const editor = useEditor()
useShortcuts()

const route = useRoute()
const unlisten: (() => void)[] = []

onMounted(async () => {
  const backend = useBackend()
  unlisten.push(await backend.onFileDrop(async (paths) => {
    const p = paths.find(x => /\.pdf$/i.test(x))
    if (p && await editor.confirmDiscard()) await editor.openFromPath(p)
  }))
  unlisten.push(await backend.onCloseRequested(async () => !editor.dirty.value || await backend.confirmDiscard('Ci sono modifiche non salvate. Vuoi uscire senza salvare?')))

  // solo sviluppo nel browser: ?demo apre il documento di prova
  if (import.meta.dev && !backend.native && route.query.demo !== undefined) {
    await editor.openFromPath('/esempio/modulo.pdf')
    if (typeof route.query.tool === 'string') editor.tool.value = route.query.tool as 'select'
    if (typeof route.query.page === 'string') editor.goToPage(Number(route.query.page))
    if (typeof route.query.zoom === 'string') editor.setZoom(Number(route.query.zoom))
    if (typeof route.query.select === 'string') {
      const f = [...editor.fields.value.values()].find(x => x.name === route.query.select)
      if (f) editor.selectField(f.id)
    }
  }
})
onBeforeUnmount(() => unlisten.forEach(u => u()))
</script>

<template>
  <div class="flex h-full flex-col bg-default">
    <AppToolbar />
    <UProgress
      v-if="editor.loading.value"
      size="2xs"
      class="absolute inset-x-0 top-12 z-30"
      aria-label="Operazione in corso"
    />
    <div
      v-if="editor.info.value"
      class="flex min-h-0 flex-1"
    >
      <ThumbnailRail />
      <DocumentScroller />
      <AppInspector />
    </div>
    <div
      v-else
      class="flex min-h-0 flex-1 items-center justify-center bg-muted"
    >
      <UEmpty
        icon="i-lucide-file-text"
        title="Apri un modulo PDF"
        description="Trascina un file nella finestra oppure scegline uno dal computer. Il file originale non viene mai modificato."
        :actions="[{ label: 'Apri PDF…', icon: 'i-lucide-folder-open', onClick: () => editor.openDialog() }]"
      />
    </div>
    <StatusBar v-if="editor.info.value" />
  </div>
</template>
