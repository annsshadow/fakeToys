<script setup lang="ts">
withDefaults(defineProps<{ loading?: boolean; error?: string }>(), { loading: false })
const emit = defineEmits<{ retry: [] }>()
</script>
<template>
  <div v-if="loading" class="o2-async" role="status">加载中…</div>
  <div v-else-if="error" class="o2-async o2-async--error" role="alert">{{ error }} <button type="button" @click="emit('retry')">重试</button></div>
  <slot v-else />
</template>
<style scoped>
.o2-async{padding:var(--space-8);text-align:center;color:var(--ink-muted)}
.o2-async--error{color:var(--color-error)}
.o2-async button{margin-left:var(--space-2);padding:6px 12px;border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface);color:var(--brand);cursor:pointer}
</style>
