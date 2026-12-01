<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import type { FieldKind } from '#shared/types/doc'
import { kindIcons, kindLabels } from '~/utils/fieldModel'
import { PX_PER_PT } from '~/utils/geometry'

const editor = useEditor()
const { tool } = editor
const hasDoc = computed(() => !!editor.info.value)
const mod = computed(() => (import.meta.client && navigator.platform.includes('Mac') ? '⌘' : 'Ctrl'))

const tools = [
  { id: 'select', label: 'Seleziona', icon: 'i-lucide-mouse-pointer-2', key: 'V' },
  { id: 'text', label: 'Modifica testo', icon: 'i-lucide-type', key: 'T' },
  { id: 'fill', label: 'Compila', icon: 'i-lucide-pencil-line', key: 'F' }
] as const

const drawKinds: FieldKind[] = ['text', 'multiline', 'comb', 'checkbox', 'radio', 'combo', 'list']
const drawItems = computed<DropdownMenuItem[]>(() => drawKinds.map(k => ({
  label: kindLabels[k],
  icon: kindIcons[k],
  type: 'checkbox' as const,
  checked: tool.value === 'draw' && editor.drawKind.value === k,
  onSelect: () => {
    editor.drawKind.value = k
    tool.value = 'draw'
  }
})))

const zoomItems = computed<DropdownMenuItem[][]>(() => [
  [25, 50, 75, 100, 125, 150, 200, 300, 400].map(z => ({ label: `${z}%`, onSelect: () => editor.setZoom(z) })),
  [
    { label: 'Adatta alla larghezza', icon: 'i-lucide-move-horizontal', onSelect: () => { editor.fit.value = 'width' } },
    { label: 'Adatta alla pagina', icon: 'i-lucide-maximize', onSelect: () => { editor.fit.value = 'page' } }
  ]
])

const projectItems = computed<DropdownMenuItem[]>(() => [
  { label: 'Salva progetto…', icon: 'i-lucide-save', kbds: [mod.value, 'S'], disabled: !hasDoc.value, onSelect: () => editor.saveProject() },
  { label: 'Apri progetto…', icon: 'i-lucide-folder-open', onSelect: () => editor.openProject() }
])

const zoomLabel = computed(() => (editor.fit.value === 'custom' ? `${editor.zoom.value}%` : editor.fit.value === 'width' ? 'Larghezza' : 'Pagina'))
const stepZoom = (d: number) => {
  const current = editor.fit.value === 'custom' ? editor.zoom.value : Math.round(editor.pageScaleNow.value / PX_PER_PT * 100)
  editor.setZoom(current + d)
}
</script>

<template>
  <header class="flex h-12 shrink-0 items-center gap-2 border-b border-default bg-default px-3">
    <div class="flex min-w-0 items-center gap-2 pe-2">
      <UIcon
        name="i-lucide-file-pen-line"
        class="size-4 shrink-0 text-primary"
      />
      <span class="max-w-64 truncate text-sm font-medium text-highlighted">{{ editor.info.value?.name ?? 'DocBuilder' }}</span>
      <span
        v-if="editor.dirty.value"
        class="size-1.5 shrink-0 rounded-full bg-warning"
        title="Modifiche non salvate"
      />
    </div>

    <USeparator
      orientation="vertical"
      class="h-5"
    />

    <UFieldGroup>
      <UTooltip
        v-for="t in tools"
        :key="t.id"
        :text="t.label"
        :kbds="[t.key]"
      >
        <UButton
          :icon="t.icon"
          :label="t.label"
          :color="tool === t.id ? 'primary' : 'neutral'"
          :variant="tool === t.id ? 'soft' : 'ghost'"
          :disabled="!hasDoc"
          :aria-pressed="tool === t.id"
          @click="tool = t.id"
        />
      </UTooltip>
      <UDropdownMenu :items="drawItems">
        <UButton
          icon="i-lucide-square-plus"
          label="Nuovo campo"
          trailing-icon="i-lucide-chevron-down"
          :color="tool === 'draw' ? 'primary' : 'neutral'"
          :variant="tool === 'draw' ? 'soft' : 'ghost'"
          :disabled="!hasDoc"
          :aria-pressed="tool === 'draw'"
        />
      </UDropdownMenu>
    </UFieldGroup>

    <USeparator
      orientation="vertical"
      class="h-5"
    />

    <UFieldGroup>
      <UTooltip
        text="Annulla"
        :kbds="[mod, 'Z']"
      >
        <UButton
          icon="i-lucide-undo-2"
          color="neutral"
          variant="ghost"
          aria-label="Annulla"
          :disabled="!editor.canUndo.value"
          @click="editor.undo()"
        />
      </UTooltip>
      <UTooltip
        text="Ripristina"
        :kbds="[mod, 'Shift', 'Z']"
      >
        <UButton
          icon="i-lucide-redo-2"
          color="neutral"
          variant="ghost"
          aria-label="Ripristina"
          :disabled="!editor.canRedo.value"
          @click="editor.redo()"
        />
      </UTooltip>
    </UFieldGroup>

    <div class="ms-auto flex items-center gap-2">
      <UFieldGroup>
        <UButton
          icon="i-lucide-minus"
          color="neutral"
          variant="ghost"
          aria-label="Riduci zoom"
          :disabled="!hasDoc"
          @click="stepZoom(-25)"
        />
        <UDropdownMenu :items="zoomItems">
          <UButton
            :label="zoomLabel"
            color="neutral"
            variant="ghost"
            class="tabular-nums min-w-20 justify-center"
            :disabled="!hasDoc"
          />
        </UDropdownMenu>
        <UButton
          icon="i-lucide-plus"
          color="neutral"
          variant="ghost"
          aria-label="Aumenta zoom"
          :disabled="!hasDoc"
          @click="stepZoom(25)"
        />
      </UFieldGroup>

      <USeparator
        orientation="vertical"
        class="h-5"
      />

      <UButton
        icon="i-lucide-folder-open"
        label="Apri"
        color="neutral"
        variant="ghost"
        @click="editor.openDialog()"
      />
      <UDropdownMenu :items="projectItems">
        <UButton
          icon="i-lucide-briefcase"
          label="Progetto"
          trailing-icon="i-lucide-chevron-down"
          color="neutral"
          variant="ghost"
        />
      </UDropdownMenu>
      <UButton
        icon="i-lucide-download"
        label="Esporta PDF"
        :disabled="!hasDoc"
        :loading="editor.loading.value"
        @click="editor.exportPdf()"
      />
      <UColorModeButton
        color="neutral"
        variant="ghost"
      />
    </div>
  </header>
</template>
