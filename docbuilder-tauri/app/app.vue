<script setup lang="ts">
useHead({
  htmlAttrs: { lang: 'it' },
  title: 'DocBuilder',
  meta: [{ name: 'viewport', content: 'width=device-width, initial-scale=1' }]
})
</script>

<template>
  <UApp :toaster="{ position: 'bottom-right' }">
    <NuxtPage />
  </UApp>
</template>
