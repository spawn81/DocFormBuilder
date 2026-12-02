<script setup lang="ts">
import type { DropdownMenuItem } from '@nuxt/ui'
import type { FieldKind } from '#shared/types/doc'
import type { MessageKey } from '~/locales/it'
import { kindIcons, kindLabel } from '~/utils/fieldModel'
import { PX_PER_PT } from '~/utils/geometry'

const editor = useEditor()
const { tool } = editor
const hasDoc = computed(() => !!editor.info.value)
const mod = computed(() => (import.meta.client && navigator.platform.includes('Mac') ? '⌘' : 'Ctrl'))

const tools = [
  { id: 'select', label: 'tool.select', icon: 'i-lucide-mouse-pointer-2', key: 'V' },
  { id: 'text', label: 'tool.text', icon: 'i-lucide-type', key: 'T' },
  { id: 'fill', label: 'tool.fill', icon: 'i-lucide-pencil-line', key: 'F' }
] as const satisfies { id: string, label: MessageKey, icon: string, key: string }[]

const drawKinds: FieldKind[] = ['text', 'multiline', 'comb', 'checkbox', 'radio', 'combo', 'list']
const drawItems = computed<DropdownMenuItem[]>(() => drawKinds.map(k => ({
  label: kindLabel(k),
  icon: kindIcons[k],
  type: 'checkbox' as const,
  checked: tool.value === 'draw' && editor.drawKind.value === k,
  onSelect: () => {
    editor.drawKind.value = k
    tool.value = 'draw'
  }
})))

const insertItems = computed<DropdownMenuItem[]>(() => [
  { label: t('tool.textbox'), icon: 'i-lucide-text-select', value: 'textbox' },
  { label: t('tool.line'), icon: 'i-lucide-minus', value: 'line' },
  { label: t('tool.rect'), icon: 'i-lucide-square', value: 'rect' }
].map(i => ({
  label: i.label,
  icon: i.icon,
  type: 'checkbox' as const,
  checked: tool.value === i.value,
  onSelect: () => {
    tool.value = i.value as 'textbox'
  }
})))
const pageItems = computed<DropdownMenuItem[]>(() => [
  { label: t('toolbar.add_page'), icon: 'i-lucide-file-plus-2', disabled: !hasDoc.value, onSelect: () => editor.addPage() },
  { label: t('toolbar.header_footer'), icon: 'i-lucide-panel-top', disabled: !hasDoc.value, onSelect: () => { hfOpen.value = true } }
])
const newOpen = toRef(editor.dialogs, 'newDocument')
const hfOpen = toRef(editor.dialogs, 'headerFooter')
const zoomItems = computed<DropdownMenuItem[][]>(() => [
  [25, 50, 75, 100, 125, 150, 200, 300, 400].map(z => ({ label: `${z}%`, onSelect: () => editor.setZoom(z) })),
  [
    { label: t('toolbar.fit_width'), icon: 'i-lucide-move-horizontal', onSelect: () => { editor.fit.value = 'width' } },
    { label: t('toolbar.fit_page'), icon: 'i-lucide-maximize', onSelect: () => { editor.fit.value = 'page' } }
  ]
])

const projectItems = computed<DropdownMenuItem[]>(() => [
  { label: t('toolbar.save_project'), icon: 'i-lucide-save', kbds: [mod.value, 'S'], disabled: !hasDoc.value, onSelect: () => editor.saveProject() },
  { label: t('toolbar.open_project'), icon: 'i-lucide-folder-open', onSelect: () => editor.openProject() },
  { type: 'separator' },
  { type: 'checkbox', label: t('toolbar.merge_borders'), checked: editor.mergeBorders.value, onUpdateChecked: (v: boolean) => { editor.mergeBorders.value = v } }
])

const zoomLabel = computed(() => (editor.fit.value === 'custom' ? `${editor.zoom.value}%` : editor.fit.value === 'width' ? t('toolbar.zoom_width') : t('toolbar.zoom_page')))
const stepZoom = (d: number) => {
  const current = editor.fit.value === 'custom' ? editor.zoom.value : Math.round(editor.pageScaleNow.value / PX_PER_PT * 100)
  editor.setZoom(current + d)
}
</script>

<template>
  <header class="flex h-12 shrink-0 items-center gap-2 border-b border-default bg-default px-3">
    <h1 class="sr-only">
      {{ t('app.title') }}
    </h1>
    <div class="flex min-w-0 items-center gap-2 pe-2">
      <UIcon
        name="i-lucide-file-pen-line"
        class="size-4 shrink-0 text-primary"
      />
      <span class="max-w-64 truncate text-sm font-medium text-highlighted">{{ editor.info.value?.name ?? t('app.name') }}</span>
      <span
        v-if="editor.dirty.value"
        class="size-1.5 shrink-0 rounded-full bg-warning"
        :title="t('toolbar.title_unsaved')"
      />
    </div>

    <USeparator
      orientation="vertical"
      class="h-5"
    />

    <UFieldGroup>
      <UTooltip
        v-for="tl in tools"
        :key="tl.id"
        :text="t(tl.label)"
        :kbds="[tl.key]"
      >
        <UButton
          :icon="tl.icon"
          :label="t(tl.label)"
          :color="tool === tl.id ? 'primary' : 'neutral'"
          :variant="tool === tl.id ? 'soft' : 'ghost'"
          :disabled="!hasDoc"
          :aria-pressed="tool === tl.id"
          @click="tool = tl.id"
        />
      </UTooltip>
      <UDropdownMenu :items="drawItems">
        <UButton
          icon="i-lucide-square-plus"
          :label="t('toolbar.nuovo_campo')"
          trailing-icon="i-lucide-chevron-down"
          :color="tool === 'draw' ? 'primary' : 'neutral'"
          :variant="tool === 'draw' ? 'soft' : 'ghost'"
          :disabled="!hasDoc"
          :aria-pressed="tool === 'draw'"
        />
      </UDropdownMenu>
      <UDropdownMenu :items="insertItems">
        <UButton
          icon="i-lucide-shapes"
          :label="t('toolbar.insert')"
          trailing-icon="i-lucide-chevron-down"
          :color="['textbox', 'line', 'rect'].includes(tool) ? 'primary' : 'neutral'"
          :variant="['textbox', 'line', 'rect'].includes(tool) ? 'soft' : 'ghost'"
          :disabled="!hasDoc"
          :aria-pressed="['textbox', 'line', 'rect'].includes(tool)"
        />
      </UDropdownMenu>
      <UDropdownMenu :items="pageItems">
        <UButton
          icon="i-lucide-file-stack"
          :label="t('toolbar.page')"
          trailing-icon="i-lucide-chevron-down"
          color="neutral"
          variant="ghost"
          :disabled="!hasDoc"
        />
      </UDropdownMenu>
    </UFieldGroup>

    <USeparator
      orientation="vertical"
      class="h-5"
    />

    <UFieldGroup>
      <UTooltip
        :text="t('toolbar.annulla')"
        :kbds="[mod, 'Z']"
      >
        <UButton
          icon="i-lucide-undo-2"
          color="neutral"
          variant="ghost"
          :aria-label="t('toolbar.annulla')"
          :disabled="!editor.canUndo.value"
          @click="editor.undo()"
        />
      </UTooltip>
      <UTooltip
        :text="t('toolbar.ripristina')"
        :kbds="[mod, 'Shift', 'Z']"
      >
        <UButton
          icon="i-lucide-redo-2"
          color="neutral"
          variant="ghost"
          :aria-label="t('toolbar.ripristina')"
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
          :aria-label="t('toolbar.riduci_zoom')"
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
          :aria-label="t('toolbar.aumenta_zoom')"
          :disabled="!hasDoc"
          @click="stepZoom(25)"
        />
      </UFieldGroup>

      <USeparator
        orientation="vertical"
        class="h-5"
      />

      <UButton
        icon="i-lucide-file-plus"
        :label="t('toolbar.new')"
        color="neutral"
        variant="ghost"
        @click="newOpen = true"
      />
      <UButton
        icon="i-lucide-folder-open"
        :label="t('toolbar.apri')"
        color="neutral"
        variant="ghost"
        @click="editor.openDialog()"
      />
      <UDropdownMenu :items="projectItems">
        <UButton
          icon="i-lucide-briefcase"
          :label="t('toolbar.progetto')"
          trailing-icon="i-lucide-chevron-down"
          color="neutral"
          variant="ghost"
        />
      </UDropdownMenu>
      <UButton
        icon="i-lucide-download"
        :label="t('toolbar.esporta_pdf')"
        :disabled="!hasDoc"
        :loading="editor.loading.value"
        @click="editor.exportPdf()"
      />
      <UColorModeButton
        color="neutral"
        variant="ghost"
      />
    </div>
    <HeaderFooterDialog v-model:open="hfOpen" />
  </header>
</template>
