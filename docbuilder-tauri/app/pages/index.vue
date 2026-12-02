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
  unlisten.push(await backend.onCloseRequested(async () => !editor.dirty.value || await backend.confirmDiscard(t('msg.discard_exit'))))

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
      :aria-label="t('app.operazione_in_corso')"
    />
    <main
      v-if="editor.info.value"
      class="flex min-h-0 flex-1"
    >
      <ThumbnailRail />
      <DocumentScroller />
      <AppInspector />
    </main>
    <main
      v-else
      class="flex min-h-0 flex-1 items-center justify-center bg-muted"
    >
      <UEmpty
        icon="i-lucide-file-text"
        :title="t('app.apri_un_modulo_pdf')"
        :description="t('app.trascina_un_file_nella_finestra_oppure')"
        :actions="[
          { label: t('empty.open_button'), icon: 'i-lucide-folder-open', onClick: () => editor.openDialog() },
          { label: t('empty.new_button'), icon: 'i-lucide-file-plus', color: 'neutral', variant: 'outline', onClick: () => { editor.dialogs.newDocument = true } }
        ]"
      />
    </main>
    <StatusBar v-if="editor.info.value" />
    <NewDocumentDialog v-model:open="editor.dialogs.newDocument" />
  </div>
</template>
