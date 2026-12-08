<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { installFocusTrap } from './focusTrap'
const props = withDefaults(defineProps<{ open: boolean; title: string; message: string; confirmText?: string; cancelText?: string; tone?: 'primary' | 'danger'; busy?: boolean }>(), { confirmText: '确定', cancelText: '取消', tone: 'primary', busy: false })
const emit = defineEmits<{ confirm: []; cancel: [] }>()
const panel = ref<HTMLElement | null>(null)
let release: (() => void) | undefined
function onKey(e: KeyboardEvent) { if (e.key === 'Escape' && props.open) emit('cancel') }
watch(() => props.open, (v) => { if (v && panel.value) release = installFocusTrap(panel.value).release; else { release?.(); release = undefined } })
onMounted(() => document.addEventListener('keydown', onKey))
onUnmounted(() => { document.removeEventListener('keydown', onKey); release?.() })
</script>
<template>
  <div v-if="open" class="o2-dialog-backdrop" @click.self="emit('cancel')">
    <div ref="panel" class="o2-dialog" role="dialog" aria-modal="true" :aria-label="title">
      <h2 class="o2-dialog__title">{{ title }}</h2>
      <p class="o2-dialog__message">{{ message }}</p>
      <div class="o2-dialog__actions">
        <button type="button" class="o2-btn o2-btn--ghost" @click="emit('cancel')">{{ cancelText }}</button>
        <button type="button" class="o2-btn" :class="tone === 'danger' ? 'o2-btn--danger' : ''" :disabled="busy" @click="emit('confirm')">{{ busy ? '处理中…' : confirmText }}</button>
      </div>
    </div>
  </div>
</template>
<style scoped>
.o2-dialog-backdrop{position:fixed;inset:0;display:grid;place-items:center;padding:var(--space-4);background:var(--overlay);z-index:1000}
.o2-dialog{width:min(440px,100%);padding:var(--space-6);background:var(--surface);border:1px solid var(--hairline);border-radius:var(--radius-lg);box-shadow:var(--shadow-elev-2)}
.o2-dialog__title{margin:0;font-size:18px;color:var(--ink)}
.o2-dialog__message{margin:var(--space-4) 0 0;font-size:14px;line-height:1.6;color:var(--ink-secondary);white-space:pre-wrap}
.o2-dialog__actions{display:flex;justify-content:flex-end;gap:var(--space-2);margin-top:var(--space-6)}
.o2-btn{padding:8px 16px;border:1px solid transparent;border-radius:var(--radius-sm);background:var(--brand);color:var(--surface);font:inherit;cursor:pointer}
.o2-btn--ghost{background:var(--surface);border-color:var(--hairline);color:var(--ink-secondary)}
.o2-btn--danger{background:var(--danger)}
.o2-btn:disabled{opacity:.6;cursor:not-allowed}
@media (prefers-reduced-motion: reduce){.o2-dialog{transition:none}}
</style>
