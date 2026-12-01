<script setup lang="ts">
const editor = useEditor()
const { currentPage } = editor
const total = computed(() => editor.info.value?.pages ?? 0)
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
</script>

<template>
  <nav
    ref="rail"
    class="flex h-full w-44 shrink-0 flex-col gap-3 overflow-y-auto border-r border-default bg-muted p-3"
    :aria-label="t('rail.pagine')"
  >
    <button
      v-for="p in total"
      :key="p"
      :data-thumb="p"
      type="button"
      class="group flex flex-col items-center gap-1 rounded-sm p-1 outline-none focus-visible:ring-2 focus-visible:ring-primary"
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
          v-if="editedPages.has(p)"
          class="size-1.5 rounded-full bg-primary"
          :title="t('rail.pagina_modificata')"
        />
      </span>
    </button>
  </nav>
</template>
