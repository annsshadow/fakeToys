<script setup lang="ts">
import type { SearchField } from './sharedTypes'
const props = defineProps<{ fields: SearchField[]; modelValue: Record<string, string>; loading?: boolean; serverSide?: boolean }>()
const emit = defineEmits<{ submit: []; reset: [] }>()
function reset() { for (const f of props.fields) props.modelValue[f.key] = ''; emit('reset') }
</script>
<template>
  <form class="o2-search" @submit.prevent="emit('submit')">
    <label v-for="f in fields" :key="f.key" class="o2-search__field">
      <span class="o2-search__label">{{ f.label }}</span>
      <select v-if="f.options" v-model="modelValue[f.key]" :aria-label="f.label">
        <option value="">全部</option>
        <option v-for="o in f.options" :key="o.value" :value="o.value">{{ o.label }}</option>
      </select>
      <input v-else v-model="modelValue[f.key]" :type="f.type || 'text'" :placeholder="f.placeholder || ''" :aria-label="f.label" />
    </label>
    <button type="submit" class="o2-btn" :disabled="loading">{{ loading ? '检索中…' : '检索' }}</button>
    <button type="button" class="o2-btn o2-btn--ghost" @click="reset">重置</button>
    <slot name="extra" />
    <span v-if="!serverSide" class="o2-search__hint">当前为前端筛选</span>
  </form>
</template>
<style scoped>
.o2-search{display:flex;flex-wrap:wrap;align-items:flex-end;gap:var(--space-3);margin-bottom:var(--space-4);padding:var(--space-4);background:var(--surface);border:1px solid var(--hairline);border-radius:var(--radius-card)}
.o2-search__field{display:flex;flex-direction:column;gap:var(--space-1);font-size:12px;color:var(--ink-secondary)}
.o2-search__field input,.o2-search__field select{min-width:180px;padding:8px 10px;border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface-2);color:var(--ink);font:inherit}
.o2-search__hint{font-size:12px;color:var(--ink-muted);align-self:center}
.o2-btn{padding:8px 16px;border:1px solid transparent;border-radius:var(--radius-sm);background:var(--brand);color:var(--surface);font:inherit;cursor:pointer}
.o2-btn:disabled{opacity:.6;cursor:not-allowed}
.o2-btn--ghost{background:var(--surface);border-color:var(--hairline);color:var(--ink-secondary)}
</style>
