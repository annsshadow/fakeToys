<script setup lang="ts">
defineProps<{ title: string; subtitle?: string; eyebrow?: string }>()
</script>
<template>
  <header class="o2-page-header">
    <p v-if="eyebrow" class="o2-eyebrow">{{ eyebrow }}</p>
    <h1 class="o2-page-title">{{ title }}</h1>
    <p v-if="subtitle" class="o2-page-subtitle">{{ subtitle }}</p>
    <p v-if="$slots.notice" class="o2-page-notice"><slot name="notice" /></p>
    <div v-if="$slots.actions" class="o2-page-actions"><slot name="actions" /></div>
  </header>
</template>
<style scoped>
.o2-page-header{margin-bottom:var(--space-6)}
.o2-eyebrow{margin:0 0 var(--space-2);font-size:12px;color:var(--ink-muted);letter-spacing:.08em;text-transform:uppercase}
.o2-page-title{margin:0;font-size:20px;font-weight:700;line-height:var(--line-height-tight);color:var(--ink)}
.o2-page-subtitle{margin:var(--space-2) 0 0;font-size:14px;color:var(--ink-secondary)}
.o2-page-notice{margin:var(--space-3) 0 0}
.o2-page-actions{display:flex;flex-wrap:wrap;gap:var(--space-2);margin-top:var(--space-4)}
</style>
