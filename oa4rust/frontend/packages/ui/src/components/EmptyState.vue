<script setup lang="ts">
withDefaults(defineProps<{ title: string; description?: string; tone?: 'empty' | 'unavailable' | 'error'; actionLabel?: string }>(), { tone: 'empty' })
const emit = defineEmits<{ action: [] }>()
</script>
<template>
  <div class="o2-empty" :class="'o2-empty--' + tone" role="note">
    <p class="o2-empty__title">{{ title }}</p>
    <p v-if="description" class="o2-empty__desc">{{ description }}</p>
    <button v-if="actionLabel" type="button" class="o2-empty__action" @click="emit('action')">{{ actionLabel }}</button>
  </div>
</template>
<style scoped>
.o2-empty{padding:var(--space-10) var(--space-4);text-align:center;color:var(--ink-muted);background:var(--surface);border:1px dashed var(--hairline);border-radius:var(--radius-card)}
.o2-empty--unavailable{background:var(--surface-2)}
.o2-empty--error{color:var(--color-error)}
.o2-empty__title{margin:0;font-size:15px;font-weight:600;color:var(--ink-secondary)}
.o2-empty__desc{margin:var(--space-2) 0 0;font-size:13px}
.o2-empty__action{margin-top:var(--space-4);min-height:var(--control-height-md);padding:var(--space-2) var(--space-4);border:1px solid var(--brand);border-radius:var(--radius-full);background:var(--surface);color:var(--brand);font-weight:var(--font-weight-semibold);cursor:pointer}
</style>
