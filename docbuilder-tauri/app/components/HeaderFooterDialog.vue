<script setup lang="ts">
import type { Family, HeaderFooter } from '#shared/types/doc'
import { defaultHeaderFooter } from '~/utils/fieldModel'
import { fromHex, toHex } from '~/utils/color'

const open = defineModel<boolean>('open', { default: false })
const editor = useEditor()

const draft = ref<HeaderFooter>(defaultHeaderFooter())
watch(open, (o) => {
  if (o) draft.value = structuredClone(editor.headerFooter.value ?? defaultHeaderFooter())
})

const families = computed(() => [{ label: t('item.sans'), value: 'sans' }, { label: t('item.serif'), value: 'serif' }])
const rows = computed(() => [
  { key: 'header' as const, title: t('hf.header') },
  { key: 'footer' as const, title: t('hf.footer') }
])
const slots = computed(() => [
  { key: 'left' as const, label: t('hf.left') },
  { key: 'center' as const, label: t('hf.center') },
  { key: 'right' as const, label: t('hf.right') }
])
const placeholders = ['{page}', '{pages}', '{date}', '{title}']

function apply() {
  const d = draft.value
  const empty = !Object.values(d.header).some(Boolean) && !Object.values(d.footer).some(Boolean)
  editor.setHeaderFooter(empty ? null : d)
  open.value = false
}

function remove() {
  editor.setHeaderFooter(null)
  open.value = false
}
</script>

<template>
  <UModal
    v-model:open="open"
    :title="t('hf.title')"
    :description="t('hf.description')"
    :ui="{ content: 'sm:max-w-2xl' }"
  >
    <template #body>
      <div class="flex flex-col gap-5">
        <section
          v-for="r in rows"
          :key="r.key"
          class="flex flex-col gap-2"
        >
          <h3 class="text-sm font-medium text-highlighted">
            {{ r.title }}
          </h3>
          <div class="grid grid-cols-3 gap-3">
            <UFormField
              v-for="s in slots"
              :key="s.key"
              :label="s.label"
            >
              <UInput
                v-model="draft[r.key][s.key]"
                class="w-full"
              />
            </UFormField>
          </div>
        </section>

        <p class="text-xs text-muted">
          {{ t('hf.placeholders') }}
          <code
            v-for="p in placeholders"
            :key="p"
            class="mx-0.5 rounded-sm bg-elevated px-1 font-mono"
          >{{ p }}</code>
        </p>

        <div class="grid grid-cols-3 gap-3">
          <UFormField :label="t('hf.doc_title')">
            <UInput
              v-model="draft.title"
              class="w-full"
            />
          </UFormField>
          <UFormField :label="t('item.family')">
            <USelect
              v-model="draft.family"
              :items="families"
              class="w-full"
              @update:model-value="draft.family = $event as Family"
            />
          </UFormField>
          <UFormField :label="t('item.size')">
            <UInputNumber
              v-model="draft.size"
              :min="5"
              :max="24"
              class="w-full"
            />
          </UFormField>
          <UFormField :label="t('hf.margin_y')">
            <UInputNumber
              v-model="draft.marginY"
              :min="10"
              :max="120"
              class="w-full"
            />
          </UFormField>
          <UFormField :label="t('hf.margin_x')">
            <UInputNumber
              v-model="draft.marginX"
              :min="10"
              :max="200"
              class="w-full"
            />
          </UFormField>
          <UFormField :label="t('hf.first_number')">
            <UInputNumber
              v-model="draft.firstNumber"
              :min="0"
              :max="9999"
              class="w-full"
            />
          </UFormField>
        </div>

        <div class="flex flex-wrap items-center gap-x-6 gap-y-2">
          <USwitch
            v-model="draft.rule"
            :label="t('hf.rule')"
          />
          <USwitch
            v-model="draft.skipFirst"
            :label="t('hf.skip_first')"
          />
          <label class="flex items-center gap-2 text-sm">
            {{ t('item.color') }}
            <input
              type="color"
              class="h-7 w-9 cursor-pointer rounded-sm border border-default bg-transparent p-0.5"
              :value="toHex(draft.color)"
              @input="draft.color = fromHex(($event.target as HTMLInputElement).value)"
            >
          </label>
        </div>
      </div>
    </template>
    <template #footer>
      <div class="flex w-full items-center gap-2">
        <UButton
          v-if="editor.headerFooter.value"
          :label="t('hf.remove')"
          icon="i-lucide-trash-2"
          color="error"
          variant="ghost"
          @click="remove"
        />
        <UButton
          :label="t('dialog.cancel')"
          color="neutral"
          variant="ghost"
          class="ms-auto"
          @click="open = false"
        />
        <UButton
          :label="t('hf.apply')"
          icon="i-lucide-check"
          @click="apply"
        />
      </div>
    </template>
  </UModal>
</template>
