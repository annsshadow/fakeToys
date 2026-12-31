<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { installFocusTrap } from './focusTrap'
import type { FormField } from './sharedTypes'
const props = withDefaults(defineProps<{ open: boolean; title: string; fields: FormField[]; modelValue: Record<string, string>; loading?: boolean; confirmText?: string }>(), { loading: false, confirmText: '提交' })
const emit = defineEmits<{ submit: []; cancel: [] }>()
const panel = ref<HTMLElement | null>(null)
let release: (() => void) | undefined
function onKey(e: KeyboardEvent) { if (e.key === 'Escape' && props.open) emit('cancel') }
function activateTrap(): void {
  if (!panel.value) return
  release?.()
  // 先记录打开前的触发元素，installFocusTrap 会把焦点移入面板。
  const active = document.activeElement
  const opener = active instanceof HTMLElement && !panel.value.contains(active) ? active : null
  release = installFocusTrap(panel.value, opener).release
}
function deactivateTrap(): void { release?.(); release = undefined }
// v-if="open" 让 panel 在更新后才挂载：必须用 flush:'post' 才能安装焦点陷阱。
watch(() => props.open, (v) => { if (v) activateTrap(); else deactivateTrap() }, { flush: 'post' })
onMounted(() => {
  document.addEventListener('keydown', onKey)
  if (props.open) activateTrap()
})
onUnmounted(() => { document.removeEventListener('keydown', onKey); deactivateTrap() })
</script>
<template>
  <div v-if="open" class="o2-dialog-backdrop" @click.self="emit('cancel')">
    <form ref="panel" class="o2-dialog" role="dialog" aria-modal="true" :aria-label="title" @submit.prevent="emit('submit')">
      <h2 class="o2-dialog__title">{{ title }}</h2>
      <label v-for="f in fields" :key="f.key" class="o2-field">
        <span>{{ f.label }}<span v-if="f.required" aria-hidden="true"> *</span></span>
        <select v-if="f.options" v-model="modelValue[f.key]" :required="f.required"><option value="">请选择</option><option v-for="o in f.options" :key="o.value" :value="o.value">{{ o.label }}</option></select>
        <textarea v-else-if="f.type === 'textarea'" v-model="modelValue[f.key]" :placeholder="f.placeholder || ''" :required="f.required" rows="3"></textarea>
        <input v-else v-model="modelValue[f.key]" :type="f.type || 'text'" :placeholder="f.placeholder || ''" :required="f.required" />
      </label>
      <div class="o2-dialog__actions">
        <button type="button" class="o2-btn o2-btn--ghost" @click="emit('cancel')">取消</button>
        <button type="submit" class="o2-btn" :disabled="loading">{{ loading ? '提交中…' : confirmText }}</button>
      </div>
    </form>
  </div>
</template>
<style scoped>
.o2-dialog-backdrop{position:fixed;inset:0;display:grid;place-items:center;padding:var(--space-4);background:var(--overlay);z-index:1000}
.o2-dialog{width:min(480px,100%);max-height:85vh;overflow:auto;padding:var(--space-6);background:var(--surface);border:1px solid var(--hairline);border-radius:var(--radius-lg);box-shadow:var(--shadow-elev-2)}
.o2-dialog__title{margin:0;font-size:18px;color:var(--ink)}
.o2-field{display:flex;flex-direction:column;gap:var(--space-1);margin-top:var(--space-4);font-size:13px;color:var(--ink-secondary)}
.o2-field input,.o2-field select,.o2-field textarea{padding:8px 10px;border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface-2);color:var(--ink);font:inherit}
.o2-dialog__actions{display:flex;justify-content:flex-end;gap:var(--space-2);margin-top:var(--space-6)}
.o2-btn{padding:8px 16px;border:1px solid transparent;border-radius:var(--radius-sm);background:var(--brand);color:var(--surface);font:inherit;cursor:pointer}
.o2-btn--ghost{background:var(--surface);border-color:var(--hairline);color:var(--ink-secondary)}
.o2-btn:disabled{opacity:.6;cursor:not-allowed}
</style>
