<script setup lang="ts">
const props = defineProps<{ page: number, run: number }>()
const editor = useEditor()

const original = computed(() => editor.originalRunText(props.page, props.run) ?? '')
const current = computed(() => editor.effectiveRunText(props.page, props.run))
const meta = computed(() => editor.runs.value.get(props.page)?.find(r => r.index === props.run))
const check = computed(() => editor.checks.value.get(`${props.page}:${props.run}`))
const changed = computed(() => current.value !== original.value)
</script>

<template>
  <div class="flex flex-col gap-4 p-3">
    <div class="flex items-center gap-2 text-xs text-muted">
      <UIcon
        name="i-lucide-type"
        class="size-4"
      />
      <span>{{ t('run.title') }}</span>
      <span class="ms-auto tabular-nums">{{ t('run.page', { n: page }) }}</span>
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
    <UAlert
      v-if="check?.ok && check.overflow"
      color="warning"
      variant="subtle"
      icon="i-lucide-triangle-alert"
      :title="t('run.testo_piu_largo_dell_originale')"
      :description="t('run.puo_sovrapporsi_al_contenuto_vicino_la')"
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
