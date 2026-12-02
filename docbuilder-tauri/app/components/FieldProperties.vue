<script setup lang="ts">
import type { Field, FieldOption, FieldPatch, Rect, Widget } from '#shared/types/doc'
import { kindIcons, kindLabel, validateFieldName } from '~/utils/fieldModel'
import { rectHeight, rectWidth } from '~/utils/geometry'

const props = defineProps<{ field: Field }>()
const editor = useEditor()
const NONE = '__none__'

const prefix = computed(() => (props.field.name.includes('.') ? props.field.name.slice(0, props.field.name.lastIndexOf('.') + 1) : ''))
const leaf = ref('')
watch(() => props.field.id, () => {
  leaf.value = props.field.name.slice(prefix.value.length)
}, { immediate: true })
watch(() => props.field.name, (n) => {
  if (n.slice(prefix.value.length) !== leaf.value) leaf.value = n.slice(prefix.value.length)
})

const nameError = computed(() => validateFieldName(prefix.value + leaf.value, editor.takenNames(), props.field.name))
function onName(v: string) {
  leaf.value = v
  if (!validateFieldName(prefix.value + v, editor.takenNames(), props.field.name)) editor.updateField(props.field.id, { name: prefix.value + v })
}

const update = (patch: FieldPatch) => editor.updateField(props.field.id, patch)

const widgetIndex = ref(0)
watch(() => props.field.id, () => {
  widgetIndex.value = 0
})
const widget = computed(() => props.field.widgets[Math.min(widgetIndex.value, props.field.widgets.length - 1)]!)
const widgetItems = computed(() => props.field.widgets.map((w: Widget, i: number) => ({ label: `${w.exportValue ?? t('field.area', { n: i + 1 })} (${t('fieldlist.page', { n: editor.pageNumber(w.page) })})`, value: i })))

function setRect(i: 0 | 1 | 2 | 3 | 'w' | 'h', v: number | null | undefined) {
  if (v === null || v === undefined || Number.isNaN(v)) return
  const r = [...widget.value.rect] as Rect
  if (i === 'w') r[2] = r[0] + Math.max(4, v)
  else if (i === 'h') r[3] = r[1] + Math.max(4, v)
  else {
    const w = rectWidth(r)
    const h = rectHeight(r)
    r[i] = v
    if (i === 0) r[2] = v + w
    if (i === 1) r[3] = v + h
  }
  editor.moveWidget(props.field.id, widgetIndex.value, r)
}

const hex = (c: number[] | null) => (c ? `#${c.map(v => Math.round(v * 255).toString(16).padStart(2, '0')).join('')}` : '#000000')
const fromHex = (h: string) => [1, 3, 5].map(i => Number.parseInt(h.slice(i, i + 2), 16) / 255)

const valueText = computed(() => (typeof props.field.value === 'string' ? props.field.value : ''))
const radioItems = computed(() => [{ label: t('field.none_option'), value: NONE }, ...props.field.widgets.map((w: Widget) => ({ label: w.exportValue ?? '', value: w.exportValue ?? '' }))])
const optionItems = computed(() => [{ label: '---', value: NONE }, ...props.field.options.map((o: FieldOption) => ({ label: o.label, value: o.value }))])

const optionsText = ref('')
watch(() => props.field.id, () => {
  optionsText.value = props.field.options.map((o: FieldOption) => (o.value === o.label ? o.value : `${o.value}=${o.label}`)).join('\n')
}, { immediate: true })
function onOptions(v: string) {
  optionsText.value = v
  const opts: FieldOption[] = v.split('\n').map(l => l.trim()).filter(Boolean).map((l) => {
    const i = l.indexOf('=')
    return i > 0 ? { value: l.slice(0, i).trim(), label: l.slice(i + 1).trim() } : { value: l, label: l }
  })
  update({ options: opts })
}

const hasFont = computed(() => ['text', 'multiline', 'comb', 'combo', 'list'].includes(props.field.kind))
const hasBorderBg = computed(() => props.field.kind !== 'button')
</script>

<template>
  <div class="flex flex-col gap-4 p-3">
    <div class="flex items-center gap-2 text-xs text-muted">
      <UIcon
        :name="kindIcons[field.kind]"
        class="size-4"
      />
      <span>{{ kindLabel(field.kind) }}</span>
      <span class="ms-auto tabular-nums">{{ t('field.page', { n: editor.pageNumber(field.widgets[0]?.page ?? 0) }) }}</span>
    </div>

    <UFormField
      :label="t('field.nome')"
      :error="nameError ?? undefined"
    >
      <div class="flex w-full items-center gap-1">
        <span
          v-if="prefix"
          class="max-w-28 truncate font-mono text-xs text-muted"
          :title="prefix"
        >{{ prefix }}</span>
        <UInput
          :model-value="leaf"
          class="w-full min-w-0"
          :ui="{ base: 'font-mono' }"
          @update:model-value="onName(String($event))"
        />
      </div>
    </UFormField>

    <UFormField :label="t('field.valore')">
      <UInput
        v-if="field.kind === 'text' || field.kind === 'comb'"
        :model-value="valueText"
        :maxlength="field.maxLen ?? undefined"
        class="w-full"
        @update:model-value="editor.setValue(field.id, String($event))"
      />
      <UTextarea
        v-else-if="field.kind === 'multiline'"
        :model-value="valueText"
        :rows="3"
        class="w-full"
        @update:model-value="editor.setValue(field.id, String($event))"
      />
      <USwitch
        v-else-if="field.kind === 'checkbox'"
        :model-value="field.value === true"
        :label="t('field.selezionata')"
        @update:model-value="editor.setValue(field.id, !!$event)"
      />
      <USelect
        v-else-if="field.kind === 'radio'"
        :model-value="valueText || NONE"
        :items="radioItems"
        class="w-full"
        @update:model-value="editor.setValue(field.id, $event === NONE ? '' : String($event))"
      />
      <USelect
        v-else-if="field.kind === 'combo' || field.kind === 'list'"
        :model-value="valueText || NONE"
        :items="optionItems"
        class="w-full"
        @update:model-value="editor.setValue(field.id, $event === NONE ? '' : String($event))"
      />
      <span
        v-else
        class="text-xs text-muted"
      >{{ t('field.not_editable') }}</span>
    </UFormField>

    <UFormField
      v-if="field.kind === 'combo' || field.kind === 'list'"
      :label="t('field.opzioni')"
      :help="t('field.una_per_riga_usa_valore_etichetta_per')"
    >
      <UTextarea
        :model-value="optionsText"
        :rows="4"
        class="w-full"
        :ui="{ base: 'font-mono' }"
        @update:model-value="onOptions(String($event))"
      />
    </UFormField>

    <div
      v-if="field.kind === 'text' || field.kind === 'comb'"
    >
      <UFormField
        :label="field.kind === 'comb' ? t('field.caselle') : t('field.max_chars')"
        :help="field.kind === 'text' ? t('field.no_limit') : undefined"
      >
        <UInputNumber
          :model-value="field.maxLen ?? 0"
          :min="field.kind === 'comb' ? 1 : 0"
          :max="500"
          class="w-full"
          @update:model-value="update({ maxLen: Number($event ?? 0) })"
        />
      </UFormField>
    </div>

    <div
      v-if="hasFont"
      class="grid grid-cols-2 gap-3"
    >
      <UFormField
        :label="t('field.corpo_pt')"
        :help="t('field.0_automatico')"
      >
        <UInputNumber
          :model-value="field.fontSize"
          :min="0"
          :max="72"
          class="w-full"
          @update:model-value="update({ fontSize: Number($event ?? 0) })"
        />
      </UFormField>
      <UFormField :label="t('field.allineamento')">
        <UFieldGroup>
          <UButton
            v-for="(a, i) in ['left', 'center', 'right']"
            :key="a"
            :icon="`i-lucide-align-${a}`"
            :aria-label="[t('field.align_left'), t('field.align_center'), t('field.align_right')][i]"
            color="neutral"
            :variant="field.quadding === i ? 'soft' : 'outline'"
            :aria-pressed="field.quadding === i"
            @click="update({ quadding: i })"
          />
        </UFieldGroup>
      </UFormField>
    </div>

    <div class="flex flex-col gap-2">
      <USwitch
        :model-value="field.required"
        :label="t('field.obbligatorio')"
        @update:model-value="update({ required: !!$event })"
      />
      <USwitch
        :model-value="field.readOnly"
        :label="t('field.sola_lettura')"
        @update:model-value="update({ readOnly: !!$event })"
      />
    </div>

    <UFormField :label="t('field.suggerimento')">
      <UInput
        :model-value="field.tooltip ?? ''"
        class="w-full"
        @update:model-value="update({ tooltip: String($event) })"
      />
    </UFormField>

    <div
      v-if="hasBorderBg"
      class="grid grid-cols-2 gap-3"
    >
      <UFormField :label="t('field.bordo')">
        <div class="flex items-center gap-2">
          <input
            type="color"
            class="h-7 w-9 cursor-pointer rounded-sm border border-default bg-transparent p-0.5"
            :class="field.border ? '' : 'opacity-30'"
            :value="hex(field.border)"
            :aria-label="t('field.colore_del_bordo')"
            @input="update({ border: fromHex(($event.target as HTMLInputElement).value) })"
          >
          <UButton
            :label="t('field.nessuno')"
            color="neutral"
            variant="link"
            size="xs"
            :disabled="!field.border"
            @click="update({ border: [] })"
          />
        </div>
      </UFormField>
      <UFormField :label="t('field.sfondo')">
        <div class="flex items-center gap-2">
          <input
            type="color"
            class="h-7 w-9 cursor-pointer rounded-sm border border-default bg-transparent p-0.5"
            :class="field.background ? '' : 'opacity-30'"
            :value="hex(field.background)"
            :aria-label="t('field.colore_dello_sfondo')"
            @input="update({ background: fromHex(($event.target as HTMLInputElement).value) })"
          >
          <UButton
            :label="t('field.nessuno')"
            color="neutral"
            variant="link"
            size="xs"
            :disabled="!field.background"
            @click="update({ background: [] })"
          />
        </div>
      </UFormField>
    </div>

    <div class="flex flex-col gap-2">
      <USelect
        v-if="field.widgets.length > 1"
        v-model="widgetIndex"
        :items="widgetItems"
        class="w-full"
        :aria-label="t('field.area_del_campo')"
      />
      <div class="grid grid-cols-2 gap-3">
        <UFormField :label="t('field.x')">
          <UInputNumber
            :model-value="Math.round(widget.rect[0] * 10) / 10"
            :format-options="{ maximumFractionDigits: 1 }"
            class="w-full"
            @update:model-value="setRect(0, $event)"
          />
        </UFormField>
        <UFormField :label="t('field.y')">
          <UInputNumber
            :model-value="Math.round(widget.rect[1] * 10) / 10"
            :format-options="{ maximumFractionDigits: 1 }"
            class="w-full"
            @update:model-value="setRect(1, $event)"
          />
        </UFormField>
        <UFormField :label="t('field.larghezza')">
          <UInputNumber
            :model-value="Math.round(rectWidth(widget.rect) * 10) / 10"
            :min="4"
            :format-options="{ maximumFractionDigits: 1 }"
            class="w-full"
            @update:model-value="setRect('w', $event)"
          />
        </UFormField>
        <UFormField :label="t('field.altezza')">
          <UInputNumber
            :model-value="Math.round(rectHeight(widget.rect) * 10) / 10"
            :min="4"
            :format-options="{ maximumFractionDigits: 1 }"
            class="w-full"
            @update:model-value="setRect('h', $event)"
          />
        </UFormField>
      </div>
      <p class="text-xs text-muted">
        {{ t('field.punti_pdf_origine_in_basso_a_sinistra') }}
      </p>
    </div>

    <div class="flex flex-wrap gap-2">
      <UButton
        v-if="field.kind === 'radio'"
        icon="i-lucide-plus"
        :label="t('field.aggiungi_scelta')"
        color="neutral"
        variant="outline"
        @click="editor.addRadioChoice(field.id, field.widgets.at(-1)!.page, [field.widgets.at(-1)!.rect[0] + 24, field.widgets.at(-1)!.rect[1], field.widgets.at(-1)!.rect[2] + 24, field.widgets.at(-1)!.rect[3]])"
      />
      <UButton
        icon="i-lucide-copy"
        :label="t('field.duplica')"
        color="neutral"
        variant="outline"
        @click="editor.duplicateField(field.id)"
      />
      <USwitch
        v-model="editor.deleteBorder.value"
        :label="t('field.delete_border')"
        class="basis-full"
      />
      <UButton
        icon="i-lucide-trash-2"
        :label="t('field.elimina')"
        color="error"
        variant="outline"
        @click="editor.deleteField(field.id)"
      />
    </div>
  </div>
</template>
