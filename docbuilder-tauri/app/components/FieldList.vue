<script setup lang="ts">
import { kindIcons, kindLabel } from '~/utils/fieldModel'

const editor = useEditor()
const query = ref('')

const rows = computed(() => {
  const q = query.value.trim().toLowerCase()
  // i campi che stanno solo su pagine eliminate non compaiono
  const all = [...editor.fields.value.values()]
    .map(f => ({ f, page: editor.pageNumber(f.widgets.find(w => editor.posOf(w.page))?.page ?? 0) }))
    .filter(r => r.page > 0)
    .sort((a, b) => a.page - b.page)
  return q ? all.filter(({ f }) => f.name.toLowerCase().includes(q) || kindLabel(f.kind).toLowerCase().includes(q)) : all
})
</script>

<template>
  <div class="flex h-full min-h-0 flex-col">
    <div class="p-3">
      <UInput
        v-model="query"
        icon="i-lucide-search"
        :placeholder="t('fieldlist.cerca_per_nome_o_tipo')"
        class="w-full"
        :aria-label="t('fieldlist.cerca_campi')"
        :ui="{ trailing: 'pe-1' }"
      >
        <template
          v-if="query"
          #trailing
        >
          <UButton
            icon="i-lucide-x"
            color="neutral"
            variant="link"
            size="xs"
            :aria-label="t('fieldlist.cancella_la_ricerca')"
            @click="query = ''"
          />
        </template>
      </UInput>
      <p class="tabular-nums mt-2 text-xs text-muted">
        {{ t('fieldlist.count', { n: rows.length, total: editor.fields.value.size }) }}
      </p>
    </div>
    <UScrollArea
      v-slot="{ item }"
      :items="rows"
      :virtualize="{ estimateSize: 32, overscan: 12 }"
      class="min-h-0 flex-1 px-1.5 pb-2"
    >
      <button
        type="button"
        class="flex h-8 w-full items-center gap-2 rounded-sm px-2 text-start text-xs outline-none hover:bg-elevated focus-visible:ring-2 focus-visible:ring-primary"
        :class="editor.selectedFieldId.value === item.f.id ? 'bg-primary/10 text-highlighted' : 'text-default'"
        @click="editor.selectField(item.f.id)"
      >
        <UIcon
          :name="kindIcons[item.f.kind]"
          class="size-3.5 shrink-0 text-muted"
        />
        <span class="min-w-0 flex-1 truncate font-mono">{{ item.f.name }}</span>
        <span class="tabular-nums shrink-0 text-muted">{{ t('fieldlist.page', { n: item.page }) }}</span>
      </button>
    </UScrollArea>
  </div>
</template>
