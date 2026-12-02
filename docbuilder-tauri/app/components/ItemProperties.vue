<script setup lang="ts">
import type { ContentItem, Family, Rect, Rgb } from '#shared/types/doc'
import { fromHex, toHex } from '~/utils/color'

const props = defineProps<{ item: ContentItem }>()
const editor = useEditor()

const update = (patch: Partial<ContentItem>) => editor.updateItem(props.item.id, patch)
const text = computed(() => (props.item.type === 'text' ? props.item : null))
const line = computed(() => (props.item.type === 'line' ? props.item : null))
const rect = computed(() => (props.item.type === 'rect' ? props.item : null))
const box = computed<Rect | null>(() => text.value?.rect ?? rect.value?.rect ?? null)
const families = computed(() => [{ label: t('item.sans'), value: 'sans' }, { label: t('item.serif'), value: 'serif' }])
const textarea = ref<{ textareaRef?: HTMLTextAreaElement } | null>(null)

// una casella appena creata: il cursore va subito nel testo
onMounted(() => {
  if (text.value?.text === t('item.default_text')) {
    nextTick(() => {
      textarea.value?.textareaRef?.focus()
      textarea.value?.textareaRef?.select()
    })
  }
})

function setBox(index: 0 | 1 | 2 | 3 | 'w' | 'h', v: number | null | undefined) {
  if (!box.value || v === null || v === undefined || Number.isNaN(v)) return
  const r = [...box.value] as Rect
  const [x1, y1, x2, y2] = normalizeRect(r)
  const next: Rect = [x1, y1, x2, y2]
  if (index === 'w') next[2] = x1 + Math.max(4, v)
  else if (index === 'h') next[1] = y2 - Math.max(4, v)
  else if (index === 0) {
    next[0] = v
    next[2] = v + (x2 - x1)
  } else if (index === 1) {
    next[1] = v
    next[3] = v + (y2 - y1)
  }
  update({ rect: next } as Partial<ContentItem>)
}

const normalizeRect = (r: Rect): Rect => [Math.min(r[0], r[2]), Math.min(r[1], r[3]), Math.max(r[0], r[2]), Math.max(r[1], r[3])]
const r1 = (v: number) => Math.round(v * 10) / 10
</script>

<template>
  <div class="flex flex-col gap-4 p-3">
    <div class="flex items-center gap-2 text-xs text-muted">
      <UIcon
        :name="item.type === 'text' ? 'i-lucide-text-select' : item.type === 'line' ? 'i-lucide-minus' : 'i-lucide-square'"
        class="size-4"
      />
      <span>{{ t(`tool.${item.type === 'text' ? 'textbox' : item.type}`) }}</span>
      <span class="ms-auto tabular-nums">{{ t('field.page', { n: editor.pageNumber(item.page) }) }}</span>
    </div>

    <template v-if="text">
      <UFormField :label="t('item.text')">
        <UTextarea
          ref="textarea"
          :model-value="text.text"
          :rows="5"
          class="w-full"
          @update:model-value="update({ text: String($event) })"
        />
      </UFormField>

      <div class="grid grid-cols-2 gap-3">
        <UFormField :label="t('item.family')">
          <USelect
            :model-value="text.family"
            :items="families"
            class="w-full"
            @update:model-value="update({ family: $event as Family })"
          />
        </UFormField>
        <UFormField :label="t('item.size')">
          <UInputNumber
            :model-value="text.size"
            :min="4"
            :max="200"
            class="w-full"
            @update:model-value="update({ size: Number($event ?? 12) })"
          />
        </UFormField>
      </div>

      <div class="flex flex-wrap items-center gap-3">
        <UFieldGroup>
          <UButton
            icon="i-lucide-bold"
            :aria-label="t('item.bold')"
            color="neutral"
            :variant="text.bold ? 'soft' : 'outline'"
            :aria-pressed="text.bold"
            @click="update({ bold: !text.bold })"
          />
          <UButton
            icon="i-lucide-italic"
            :aria-label="t('item.italic')"
            color="neutral"
            :variant="text.italic ? 'soft' : 'outline'"
            :aria-pressed="text.italic"
            @click="update({ italic: !text.italic })"
          />
        </UFieldGroup>
        <UFieldGroup>
          <UButton
            v-for="(a, n) in ['left', 'center', 'right']"
            :key="a"
            :icon="`i-lucide-align-${a}`"
            :aria-label="[t('field.align_left'), t('field.align_center'), t('field.align_right')][n]"
            color="neutral"
            :variant="text.align === n ? 'soft' : 'outline'"
            :aria-pressed="text.align === n"
            @click="update({ align: n })"
          />
        </UFieldGroup>
        <input
          type="color"
          class="h-7 w-9 cursor-pointer rounded-sm border border-default bg-transparent p-0.5"
          :value="toHex(text.color)"
          :aria-label="t('item.color')"
          @input="update({ color: fromHex(($event.target as HTMLInputElement).value) })"
        >
      </div>
    </template>

    <template v-if="line">
      <div class="grid grid-cols-2 gap-3">
        <UFormField :label="t('item.width')">
          <UInputNumber
            :model-value="line.width"
            :min="0.25"
            :max="40"
            :step="0.25"
            :format-options="{ maximumFractionDigits: 2 }"
            class="w-full"
            @update:model-value="update({ width: Number($event ?? 1) })"
          />
        </UFormField>
        <UFormField :label="t('item.color')">
          <input
            type="color"
            class="h-7 w-9 cursor-pointer rounded-sm border border-default bg-transparent p-0.5"
            :value="toHex(line.color)"
            :aria-label="t('item.color')"
            @input="update({ color: fromHex(($event.target as HTMLInputElement).value) })"
          >
        </UFormField>
      </div>
      <USwitch
        :model-value="line.dashed"
        :label="t('item.dashed')"
        @update:model-value="update({ dashed: !!$event })"
      />
    </template>

    <template v-if="rect">
      <UFormField :label="t('item.width')">
        <UInputNumber
          :model-value="rect.width"
          :min="0.25"
          :max="40"
          :step="0.25"
          :format-options="{ maximumFractionDigits: 2 }"
          class="w-full"
          @update:model-value="update({ width: Number($event ?? 1) })"
        />
      </UFormField>
      <div class="grid grid-cols-2 gap-3">
        <UFormField :label="t('item.stroke')">
          <div class="flex items-center gap-2">
            <input
              type="color"
              class="h-7 w-9 cursor-pointer rounded-sm border border-default bg-transparent p-0.5"
              :class="rect.stroke ? '' : 'opacity-30'"
              :value="toHex(rect.stroke)"
              :aria-label="t('item.stroke')"
              @input="update({ stroke: fromHex(($event.target as HTMLInputElement).value) })"
            >
            <UButton
              :label="t('item.none')"
              color="neutral"
              variant="link"
              size="xs"
              :disabled="!rect.stroke"
              @click="update({ stroke: null })"
            />
          </div>
        </UFormField>
        <UFormField :label="t('item.fill')">
          <div class="flex items-center gap-2">
            <input
              type="color"
              class="h-7 w-9 cursor-pointer rounded-sm border border-default bg-transparent p-0.5"
              :class="rect.fill ? '' : 'opacity-30'"
              :value="toHex(rect.fill)"
              :aria-label="t('item.fill')"
              @input="update({ fill: fromHex(($event.target as HTMLInputElement).value) as Rgb })"
            >
            <UButton
              :label="t('item.none')"
              color="neutral"
              variant="link"
              size="xs"
              :disabled="!rect.fill"
              @click="update({ fill: null })"
            />
          </div>
        </UFormField>
      </div>
    </template>

    <div
      v-if="box"
      class="grid grid-cols-2 gap-3"
    >
      <UFormField label="X">
        <UInputNumber
          :model-value="r1(normalizeRect(box)[0])"
          :format-options="{ maximumFractionDigits: 1 }"
          class="w-full"
          @update:model-value="setBox(0, $event)"
        />
      </UFormField>
      <UFormField label="Y">
        <UInputNumber
          :model-value="r1(normalizeRect(box)[1])"
          :format-options="{ maximumFractionDigits: 1 }"
          class="w-full"
          @update:model-value="setBox(1, $event)"
        />
      </UFormField>
      <UFormField :label="t('field.larghezza')">
        <UInputNumber
          :model-value="r1(normalizeRect(box)[2] - normalizeRect(box)[0])"
          :min="4"
          :format-options="{ maximumFractionDigits: 1 }"
          class="w-full"
          @update:model-value="setBox('w', $event)"
        />
      </UFormField>
      <UFormField :label="t('field.altezza')">
        <UInputNumber
          :model-value="r1(normalizeRect(box)[3] - normalizeRect(box)[1])"
          :min="4"
          :format-options="{ maximumFractionDigits: 1 }"
          class="w-full"
          @update:model-value="setBox('h', $event)"
        />
      </UFormField>
    </div>
    <p
      v-if="box"
      class="text-xs text-muted"
    >
      {{ t('field.punti_pdf_origine_in_basso_a_sinistra') }}
    </p>

    <UButton
      icon="i-lucide-trash-2"
      :label="t('field.elimina')"
      color="error"
      variant="outline"
      class="self-start"
      @click="editor.deleteItem(item.id)"
    />
  </div>
</template>
