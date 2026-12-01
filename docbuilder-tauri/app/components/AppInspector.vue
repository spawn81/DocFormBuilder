<script setup lang="ts">
const editor = useEditor()
const tab = ref<'props' | 'fields'>('props')
const items = [{ label: 'Proprietà', value: 'props' }, { label: 'Campi', value: 'fields' }]

watch(() => [editor.selectedFieldId.value, editor.selectedRun.value], () => {
  if (editor.selectedFieldId.value || editor.selectedRun.value) tab.value = 'props'
})
</script>

<template>
  <aside
    class="flex h-full w-80 shrink-0 flex-col border-l border-default bg-default"
    aria-label="Pannello laterale"
  >
    <div class="shrink-0 border-b border-default p-2">
      <UTabs
        v-model="tab"
        :items="items"
        :content="false"
        variant="pill"
        class="w-full"
      />
    </div>
    <div class="min-h-0 flex-1 overflow-y-auto">
      <template v-if="tab === 'props'">
        <FieldProperties
          v-if="editor.selectedField.value"
          :key="editor.selectedField.value.id"
          :field="editor.selectedField.value"
        />
        <RunProperties
          v-else-if="editor.selectedRun.value"
          :page="editor.selectedRun.value.page"
          :run="editor.selectedRun.value.run"
        />
        <div
          v-else
          class="flex flex-col gap-3 p-4 text-xs text-muted"
        >
          <p class="text-sm text-default">
            Nessuna selezione
          </p>
          <p>Con <strong class="text-default">Seleziona</strong> clicca un campo per modificarne proprietà, posizione e dimensione.</p>
          <p>Con <strong class="text-default">Modifica testo</strong> clicca una riga del documento per riscriverla.</p>
          <p>Con <strong class="text-default">Compila</strong> inserisci i valori direttamente nei campi.</p>
        </div>
      </template>
      <FieldList
        v-else
        class="h-full"
      />
    </div>
  </aside>
</template>
