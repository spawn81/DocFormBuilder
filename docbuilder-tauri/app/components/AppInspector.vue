<script setup lang="ts">
const editor = useEditor()
const tab = ref<'props' | 'fields'>('props')
const items = computed(() => [{ label: t('inspector.tab_props'), value: 'props' }, { label: t('inspector.tab_fields'), value: 'fields' }])

watch(() => [editor.selectedFieldId.value, editor.selectedRun.value, editor.selectedItemId.value, editor.group.value.size], () => {
  if (editor.selectedFieldId.value || editor.selectedRun.value || editor.selectedItemId.value || editor.group.value.size) tab.value = 'props'
})
</script>

<template>
  <aside
    class="flex h-full w-80 shrink-0 flex-col border-l border-default bg-default"
    :aria-label="t('inspector.pannello_laterale')"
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
        <GroupProperties v-if="editor.group.value.size > 1" />
        <ItemProperties
          v-else-if="editor.selectedItem.value"
          :key="editor.selectedItem.value.id"
          :item="editor.selectedItem.value"
        />
        <FieldProperties
          v-else-if="editor.selectedField.value"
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
            {{ t('inspector.nessuna_selezione') }}
          </p>
          <p>{{ t('inspector.with') }} <strong class="text-default">{{ t('tool.select') }}</strong> {{ t('inspector.hint_select') }}</p>
          <p>{{ t('inspector.hint_multi') }}</p>
          <p>{{ t('inspector.with') }} <strong class="text-default">{{ t('tool.text') }}</strong> {{ t('inspector.hint_text') }}</p>
          <p>{{ t('inspector.with') }} <strong class="text-default">{{ t('tool.fill') }}</strong> {{ t('inspector.hint_fill') }}</p>
        </div>
      </template>
      <FieldList
        v-else
        class="h-full"
      />
    </div>
  </aside>
</template>
