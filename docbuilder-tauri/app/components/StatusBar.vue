<script setup lang="ts">
const editor = useEditor()
const toolLabel = computed(() => ({ select: 'Seleziona', text: 'Modifica testo', fill: 'Compila', draw: 'Nuovo campo' })[editor.tool.value])
const textCount = computed(() => [...editor.textEdits.value.values()].filter(e => e.text !== editor.originalRunText(e.page, e.run)).length)
const zoomText = computed(() => (editor.fit.value === 'custom' ? `${editor.zoom.value}%` : editor.fit.value === 'width' ? 'Adatta larghezza' : 'Adatta pagina'))
</script>

<template>
  <footer class="tabular-nums flex h-7 shrink-0 items-center gap-4 border-t border-default bg-muted px-3 text-xs text-muted">
    <span>Pagina {{ editor.currentPage.value }} di {{ editor.info.value?.pages ?? 0 }}</span>
    <span>{{ zoomText }}</span>
    <span>{{ editor.fields.value.size }} campi</span>
    <span v-if="textCount">{{ textCount }} {{ textCount === 1 ? 'riga modificata' : 'righe modificate' }}</span>
    <span class="ms-auto flex items-center gap-1.5">
      <span
        v-if="editor.dirty.value"
        class="size-1.5 rounded-full bg-warning"
      />
      {{ editor.dirty.value ? 'Modifiche non salvate' : 'Nessuna modifica' }}
    </span>
    <span class="text-highlighted">Modalità: {{ toolLabel }}</span>
  </footer>
</template>
