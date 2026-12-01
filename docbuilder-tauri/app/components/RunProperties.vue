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
      <span>Riga di testo</span>
      <span class="ms-auto tabular-nums">pagina {{ page }}</span>
    </div>

    <UFormField label="Testo attuale">
      <p class="rounded-sm border border-default bg-muted p-2 text-xs break-words whitespace-pre-wrap text-highlighted">
        {{ current }}
      </p>
    </UFormField>

    <UFormField
      v-if="changed"
      label="Testo originale"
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
        Font
      </dt>
      <dd class="font-mono">
        {{ meta.baseFont || meta.font }}
      </dd>
      <dt class="text-muted">
        Corpo
      </dt>
      <dd class="tabular-nums">
        {{ meta.size }} pt
      </dd>
      <dt class="text-muted">
        Frammenti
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
      title="Modifica non applicabile"
      :description="check.error ?? undefined"
    />
    <UAlert
      v-else-if="check?.usedFallback"
      color="warning"
      variant="subtle"
      icon="i-lucide-triangle-alert"
      title="Font sostitutivo"
      description="Alcuni caratteri non esistono nel font del documento e vengono scritti con un font simile."
    />
    <UAlert
      v-if="check?.ok && check.overflow"
      color="warning"
      variant="subtle"
      icon="i-lucide-triangle-alert"
      title="Testo più largo dell'originale"
      description="Può sovrapporsi al contenuto vicino. La pagina non viene riflusso."
    />

    <UButton
      v-if="changed"
      icon="i-lucide-rotate-ccw"
      label="Ripristina originale"
      color="neutral"
      variant="outline"
      class="self-start"
      @click="editor.setRunText(page, run, original)"
    />
  </div>
</template>
