<script setup lang="ts">
const editor = useEditor()
const count = computed(() => editor.group.value.size)
const fieldCount = computed(() => [...editor.group.value].filter(k => k.startsWith('f:')).length)
const itemCount = computed(() => [...editor.group.value].filter(k => k.startsWith('i:')).length)
const contentCount = computed(() => count.value - fieldCount.value - itemCount.value)
const deletable = computed(() => fieldCount.value + itemCount.value > 0)
const right = ref(0)
const down = ref(0)

function apply() {
  // sullo schermo "in basso" è verso l'alto delle coordinate PDF negative
  editor.moveSelection(Number(right.value) || 0, -(Number(down.value) || 0))
  right.value = 0
  down.value = 0
}
</script>

<template>
  <div class="flex flex-col gap-4 p-4">
    <div>
      <p class="text-sm font-medium text-highlighted">
        {{ count === 1 ? t('group.title_one') : t('group.title', { n: count }) }}
      </p>
      <p class="tabular-nums mt-1 text-xs text-muted">
        {{ t('group.detail', { fields: fieldCount, items: itemCount, content: contentCount }) }}
      </p>
    </div>
    <p class="text-xs text-muted">
      {{ t('group.hint') }}
    </p>
    <form
      class="flex flex-col gap-3"
      @submit.prevent="apply"
    >
      <p class="text-xs font-medium text-default">
        {{ t('group.move_by') }}
      </p>
      <div class="grid grid-cols-2 gap-3">
        <UFormField :label="t('group.right')">
          <UInput
            v-model.number="right"
            type="number"
            step="1"
            class="tabular-nums w-full"
          />
        </UFormField>
        <UFormField :label="t('group.down')">
          <UInput
            v-model.number="down"
            type="number"
            step="1"
            class="tabular-nums w-full"
          />
        </UFormField>
      </div>
      <UButton
        type="submit"
        icon="i-lucide-move"
        :label="t('group.apply')"
        color="neutral"
        variant="subtle"
        :disabled="!right && !down"
      />
    </form>
    <div class="flex gap-2">
      <UButton
        icon="i-lucide-x"
        :label="t('group.clear')"
        color="neutral"
        variant="ghost"
        @click="editor.clearSelection()"
      />
      <UButton
        icon="i-lucide-trash-2"
        :label="t('group.delete')"
        color="error"
        variant="ghost"
        :disabled="!deletable"
        @click="editor.deleteSelection()"
      />
    </div>
  </div>
</template>
