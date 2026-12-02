<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'

const editor = useEditor()
const { currentPage } = editor
const total = computed(() => editor.pageCount.value)
const editedPages = computed(() => {
  const s = new Set<number>()
  for (const e of editor.textEdits.value.values()) s.add(e.page)
  return s
})
const rail = ref<HTMLElement | null>(null)
watch(currentPage, async (p) => {
  await nextTick()
  rail.value?.querySelector(`[data-thumb="${p}"]`)?.scrollIntoView({ block: 'nearest' })
})

const menu = (p: number): DropdownMenuItem[][] => [
  [
    { label: t('rail.duplica'), icon: 'i-lucide-copy', onSelect: () => editor.duplicatePage(p) },
    { label: t('rail.su'), icon: 'i-lucide-arrow-up', disabled: p === 1, onSelect: () => editor.movePage(p, p - 1) },
    { label: t('rail.giu'), icon: 'i-lucide-arrow-down', disabled: p === total.value, onSelect: () => editor.movePage(p, p + 1) }
  ],
  [{ label: t('rail.elimina'), icon: 'i-lucide-trash-2', color: 'error', disabled: total.value <= 1, onSelect: () => editor.deletePage(p) }]
]

// trascinamento per riordinare
const dragFrom = ref<number | null>(null)
const dragOver = ref<number | null>(null)
function onDrop(to: number) {
  const from = dragFrom.value
  dragFrom.value = null
  dragOver.value = null
  if (from !== null) editor.movePage(from, to)
}
</script>

<template>
  <nav
    ref="rail"
    class="flex h-full w-44 shrink-0 flex-col gap-3 overflow-y-auto border-r border-default bg-muted p-3"
    :aria-label="t('rail.pagine')"
  >
    <div
      v-for="p in total"
      :key="p"
      class="group relative rounded-sm"
      :class="dragOver === p && dragFrom !== p ? 'bg-primary/10 ring-2 ring-primary' : ''"
      draggable="true"
      @dragstart="dragFrom = p"
      @dragend="dragFrom = null; dragOver = null"
      @dragover.prevent="dragOver = p"
      @drop.prevent="onDrop(p)"
    >
      <button
        :data-thumb="p"
        type="button"
        class="flex w-full flex-col items-center gap-1 rounded-sm p-1 outline-none focus-visible:ring-2 focus-visible:ring-primary"
        :aria-current="currentPage === p ? 'page' : undefined"
        @click="editor.goToPage(p)"
      >
        <ThumbnailCanvas
          :page="p"
          :selected="currentPage === p"
        />
        <span
          class="tabular-nums flex items-center gap-1 text-xs"
          :class="currentPage === p ? 'font-medium text-highlighted' : 'text-muted'"
        >
          {{ p }}
          <span
            v-if="editedPages.has(editor.keyAt(p))"
            class="size-1.5 rounded-full bg-primary"
            :title="t('rail.pagina_modificata')"
          />
        </span>
      </button>
      <UDropdownMenu :items="menu(p)">
        <UButton
          icon="i-lucide-ellipsis"
          size="xs"
          color="neutral"
          variant="subtle"
          class="absolute end-2 top-2 opacity-0 transition-opacity focus-visible:opacity-100 group-focus-within:opacity-100 group-hover:opacity-100"
          :aria-label="t('rail.azioni_pagina', { n: p })"
        />
      </UDropdownMenu>
    </div>
  </nav>
</template>
