<script setup lang="ts">
const props = defineProps<{ page: number, run: number }>()
const editor = useEditor()

const original = computed(() => editor.originalRunText(props.page, props.run) ?? '')
const current = computed(() => editor.effectiveRunText(props.page, props.run))
const meta = computed(() => editor.runs.value.get(props.page)?.find(r => r.index === props.run))
const check = computed(() => editor.checks.value.get(`${props.page}:${props.run}`))
const changed = computed(() => current.value !== original.value)
const collisions = computed(() => editor.activeCollisions(props.page, props.run))
const fitted = computed(() => editor.textEdits.value.get(`${props.page}:${props.run}`)?.fitTo !== undefined && check.value?.fit)
const dismissed = ref('')
const hasFieldCollision = computed(() => !!collisions.value?.items.some(i => i.kind === 'field'))
const alertKey = computed(() => `${current.value}`)
const showCollision = computed(() => !!collisions.value?.items.length && dismissed.value !== alertKey.value && !fitted.value)
const names = computed(() => collisions.value?.items.map(i => (i.kind === 'field' ? t('run.collision_field', { name: i.name ?? '' }) : t('run.collision_text'))) ?? [])
</script>

<template>
  <div class="flex flex-col gap-4 p-3">
    <div class="flex items-center gap-2 text-xs text-muted">
      <UIcon
        name="i-lucide-type"
        class="size-4"
      />
      <span>{{ t('run.title') }}</span>
      <span class="ms-auto tabular-nums">{{ t('run.page', { n: editor.pageNumber(page) }) }}</span>
    </div>

    <UFormField :label="t('run.testo_attuale')">
      <p class="rounded-sm border border-default bg-muted p-2 text-xs break-words whitespace-pre-wrap text-highlighted">
        {{ current }}
      </p>
    </UFormField>

    <UFormField
      v-if="changed"
      :label="t('run.testo_originale')"
    >
      <p class="rounded-sm border border-default p-2 text-xs break-words whitespace-pre-wrap text-muted">
        {{ original }}
      </p>
    </UFormField>

    <dl
      v-if="meta"
      class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs"
    >
      <dt class="text-muted">
        {{ t('run.font') }}
      </dt>
      <dd class="font-mono">
        {{ meta.baseFont || meta.font }}
      </dd>
      <dt class="text-muted">
        {{ t('run.corpo') }}
      </dt>
      <dd class="tabular-nums">
        {{ meta.size }} pt
      </dd>
      <dt class="text-muted">
        {{ t('run.frammenti') }}
      </dt>
      <dd class="tabular-nums">
        {{ meta.fragments }}
      </dd>
    </dl>

    <UAlert
      v-if="showCollision"
      color="warning"
      variant="subtle"
      icon="i-lucide-triangle-alert"
      :title="t('run.collision_title')"
    >
      <template #description>
        <ul class="list-disc ps-4">
          <li
            v-for="(n, i) in names"
            :key="i"
          >
            {{ n }}
          </li>
        </ul>
        <p
          v-if="!collisions?.fitPossible"
          class="mt-2"
        >
          {{ t('run.fit_impossible') }}
        </p>
      </template>
      <template #actions>
        <UTooltip :text="t('run.fit_hint')">
          <UButton
            :label="t('run.fit')"
            size="xs"
            :disabled="!collisions?.fitPossible"
            @click="editor.fitRun(page, run)"
          />
        </UTooltip>
        <UTooltip
          v-if="hasFieldCollision"
          :text="t('run.shift_hint')"
        >
          <UButton
            :label="t('run.shift')"
            size="xs"
            color="neutral"
            variant="outline"
            @click="editor.shiftFieldsForRun(page, run)"
          />
        </UTooltip>
        <UButton
          :label="t('run.keep')"
          size="xs"
          color="neutral"
          variant="ghost"
          @click="dismissed = alertKey"
        />
      </template>
    </UAlert>
    <UAlert
      v-if="fitted && check?.fit"
      color="neutral"
      variant="subtle"
      icon="i-lucide-minimize-2"
      :title="t('run.fitted', { w: Math.round(check.fit[0] * 100), s: Math.round(check.fit[1] * 100) })"
    >
      <template #actions>
        <UButton
          :label="t('run.unfit')"
          size="xs"
          color="neutral"
          variant="outline"
          @click="editor.unfitRun(page, run)"
        />
      </template>
    </UAlert>

    <UAlert
      v-if="check && !check.ok"
      color="error"
      variant="subtle"
      icon="i-lucide-circle-alert"
      :title="t('run.modifica_non_applicabile')"
      :description="check.error ?? undefined"
    />
    <UAlert
      v-else-if="check?.usedFallback"
      color="warning"
      variant="subtle"
      icon="i-lucide-triangle-alert"
      :title="t('run.font_sostitutivo')"
      :description="t('run.alcuni_caratteri_non_esistono_nel_font')"
    />
    <UButton
      v-if="changed"
      icon="i-lucide-rotate-ccw"
      :label="t('run.ripristina_originale')"
      color="neutral"
      variant="outline"
      class="self-start"
      @click="editor.setRunText(page, run, original)"
    />
  </div>
</template>
