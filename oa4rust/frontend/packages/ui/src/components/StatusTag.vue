<script setup lang="ts">
const props = withDefaults(defineProps<{ status: string; toneMap?: Record<string, string>; labelMap?: Record<string, string> }>(), {})
const DEFAULT_TONES: Record<string, string> = { draft: 'neutral', pending: 'warn', processing: 'warn', published: 'success', completed: 'success', done: 'success', canceled: 'danger', rejected: 'danger', error: 'danger' }
function tone(): string { const t = props.toneMap?.[props.status] ?? DEFAULT_TONES[props.status] ?? 'neutral'; return t === 'warning' ? 'warn' : t }
</script>
<template>
  <span class="o2-status" :class="'o2-status--' + tone()">{{ labelMap?.[status] ?? status }}</span>
</template>
<style scoped>
.o2-status{display:inline-block;padding:2px 10px;border-radius:999px;font-size:12px;line-height:1.6;background:var(--surface-2);color:var(--ink-secondary)}
.o2-status--success{background:var(--brand-soft);color:var(--success)}
.o2-status--warn{background:var(--brand-soft);color:var(--color-warning)}
.o2-status--danger{background:var(--brand-soft);color:var(--danger)}
</style>
