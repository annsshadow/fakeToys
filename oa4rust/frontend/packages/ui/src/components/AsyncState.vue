<script setup lang="ts">
// retryLabel / retryable 是 t454 的最小扩展：迁移页面要保持原文案（「重新加载」）
// 或原本没有重试按钮的语义；默认值与既有用法（AccountManagementView）不变。
withDefaults(defineProps<{ loading?: boolean; error?: string; retryLabel?: string; retryable?: boolean }>(), { loading: false, retryLabel: '重试', retryable: true })
const emit = defineEmits<{ retry: [] }>()
</script>
<template>
  <div v-if="loading" class="o2-async" role="status">加载中…</div>
  <div v-else-if="error" class="o2-async o2-async--error" role="alert">{{ error }} <button v-if="retryable" type="button" @click="emit('retry')">{{ retryLabel }}</button></div>
  <slot v-else />
</template>
<style scoped>
.o2-async{padding:var(--space-8);text-align:center;color:var(--ink-muted)}
.o2-async--error{color:var(--color-error)}
.o2-async button{margin-left:var(--space-2);padding:6px 12px;border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface);color:var(--brand);cursor:pointer}
</style>
