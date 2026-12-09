<script setup lang="ts">
withDefaults(defineProps<{ tone?: 'info' | 'warn' | 'danger'; text: string }>(), { tone: 'info' })
</script>
<template>
  <div class="o2-notice" :class="'o2-notice--' + tone" role="note"><span class="o2-notice__dot" aria-hidden="true"></span><span>{{ text }}</span></div>
</template>
<style scoped>
.o2-notice{display:flex;gap:var(--space-2);align-items:flex-start;padding:var(--space-3) var(--space-4);border:1px solid var(--hairline);border-left:3px solid var(--brand);border-radius:var(--radius-md);background:var(--surface);color:var(--ink-secondary);font-size:13px;line-height:1.5}
.o2-notice--warn{border-left-color:var(--color-warning)}
.o2-notice--danger{border-left-color:var(--danger)}
.o2-notice__dot{flex:none;width:6px;height:6px;margin-top:7px;border-radius:50%;background:currentColor}
</style>
