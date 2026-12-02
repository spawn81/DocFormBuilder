<script setup lang="ts">
import type { MessageKey } from '~/locales/it'

const editor = useEditor()
const toolLabel = computed(() => t(`tool.${editor.tool.value}` as MessageKey))
const textCount = computed(() => [...editor.textEdits.value.values()].filter(e => e.text !== editor.originalRunText(e.page, e.run)).length)
const zoomText = computed(() => (editor.fit.value === 'custom' ? `${editor.zoom.value}%` : editor.fit.value === 'width' ? t('status.fit_width') : t('status.fit_page')))
</script>

<template>
  <footer class="tabular-nums flex h-7 shrink-0 items-center gap-4 border-t border-default bg-muted px-3 text-xs text-muted">
    <span>{{ t('status.page', { page: editor.currentPage.value, total: editor.pageCount.value }) }}</span>
    <span>{{ zoomText }}</span>
    <span>{{ t('status.fields', { n: [...editor.fields.value.values()].filter(f => f.widgets.some(w => editor.posOf(w.page))).length }) }}</span>
    <span v-if="textCount">{{ textCount === 1 ? t('status.row_changed', { n: textCount }) : t('status.rows_changed', { n: textCount }) }}</span>
    <span
      v-if="editor.previewing.value"
      class="flex items-center gap-1.5"
    >
      <UIcon
        name="i-lucide-loader-circle"
        class="size-3.5 animate-spin"
      />
      {{ t('status.preview') }}
    </span>
    <span class="ms-auto flex items-center gap-1.5">
      <span
        v-if="editor.dirty.value"
        class="size-1.5 rounded-full bg-warning"
      />
      {{ editor.dirty.value ? t('status.unsaved') : t('status.clean') }}
    </span>
    <span class="text-highlighted">{{ t('status.mode', { mode: toolLabel }) }}</span>
  </footer>
</template>
