<script setup lang="ts">
const open = defineModel<boolean>('open', { default: false })
const editor = useEditor()

/** Dimensioni in punti, in verticale. */
const formats = [
  { label: 'A4 (210 × 297 mm)', value: 'a4', w: 595.28, h: 841.89 },
  { label: 'A5 (148 × 210 mm)', value: 'a5', w: 419.53, h: 595.28 },
  { label: 'A3 (297 × 420 mm)', value: 'a3', w: 841.89, h: 1190.55 },
  { label: 'Lettera (8,5 × 11 pollici)', value: 'letter', w: 612, h: 792 },
  { label: 'Legal (8,5 × 14 pollici)', value: 'legal', w: 612, h: 1008 }
]

const format = ref('a4')
const landscape = ref(false)
const pages = ref(1)
const busy = ref(false)

async function create() {
  const f = formats.find(x => x.value === format.value)!
  busy.value = true
  const ok = await editor.newDocument({ width: landscape.value ? f.h : f.w, height: landscape.value ? f.w : f.h, pages: Math.min(500, Math.max(1, Math.round(pages.value))) })
  busy.value = false
  if (ok) open.value = false
}
</script>

<template>
  <UModal
    v-model:open="open"
    :title="t('new.title')"
    :description="t('new.description')"
  >
    <template #body>
      <div class="flex flex-col gap-4">
        <UFormField :label="t('new.format')">
          <USelect
            v-model="format"
            :items="formats"
            class="w-full"
          />
        </UFormField>
        <UFormField :label="t('new.orientation')">
          <UFieldGroup>
            <UButton
              icon="i-lucide-rectangle-vertical"
              :label="t('new.portrait')"
              color="neutral"
              :variant="landscape ? 'outline' : 'soft'"
              :aria-pressed="!landscape"
              @click="landscape = false"
            />
            <UButton
              icon="i-lucide-rectangle-horizontal"
              :label="t('new.landscape')"
              color="neutral"
              :variant="landscape ? 'soft' : 'outline'"
              :aria-pressed="landscape"
              @click="landscape = true"
            />
          </UFieldGroup>
        </UFormField>
        <UFormField :label="t('new.pages')">
          <UInputNumber
            v-model="pages"
            :min="1"
            :max="500"
            class="w-32"
          />
        </UFormField>
      </div>
    </template>
    <template #footer>
      <div class="flex w-full justify-end gap-2">
        <UButton
          :label="t('dialog.cancel')"
          color="neutral"
          variant="ghost"
          @click="open = false"
        />
        <UButton
          :label="t('new.create')"
          icon="i-lucide-file-plus"
          :loading="busy"
          @click="create"
        />
      </div>
    </template>
  </UModal>
</template>
