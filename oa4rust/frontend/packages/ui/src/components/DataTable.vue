<script setup lang="ts">
import type { TableColumn } from './sharedTypes'
withDefaults(defineProps<{ columns: TableColumn[]; rows: Array<Record<string, unknown>>; rowKey: (row: Record<string, unknown>, index: number) => string; loading?: boolean; emptyText?: string; selectedKey?: string; tableAttrs?: Record<string, string>; rowAttrs?: (row: Record<string, unknown>) => Record<string, string> }>(), { emptyText: '暂无数据' })
const emit = defineEmits<{ rowClick: [row: Record<string, unknown>] }>()
function cell(row: Record<string, unknown>, key: string): string { const v = row[key]; return v === undefined || v === null || v === '' ? '—' : String(v) }
function onRowKeydown(event: KeyboardEvent, row: Record<string, unknown>): void {
  if (event.target !== event.currentTarget) return
  if (event.key !== 'Enter' && event.key !== ' ') return
  event.preventDefault()
  emit('rowClick', row)
}
</script>
<template>
  <div class="o2-table-wrap">
    <table class="o2-table" v-bind="tableAttrs">
      <thead><tr><th v-for="c in columns" :key="c.key" :style="c.width ? { width: c.width } : undefined" :class="c.align ? 'align-' + c.align : undefined">{{ c.label }}</th><th v-if="$slots.actions" class="align-right">操作</th></tr></thead>
      <tbody>
        <tr v-if="loading"><td :colspan="columns.length + ($slots.actions ? 1 : 0)" class="o2-table__state">加载中…</td></tr>
        <tr v-else-if="!rows.length"><td :colspan="columns.length + ($slots.actions ? 1 : 0)" class="o2-table__state">{{ emptyText }}</td></tr>
        <tr
          v-for="(row, index) in rows"
          v-else
          :key="rowKey(row, index)"
          :class="{ 'is-selected': selectedKey === rowKey(row, index) }"
          v-bind="rowAttrs ? rowAttrs(row) : undefined"
          @click="emit('rowClick', row)"
          @keydown="onRowKeydown($event, row)"
        >
          <td v-for="c in columns" :key="c.key" :class="c.align ? 'align-' + c.align : undefined">
            <slot :name="'cell-' + c.key" :row="row" :value="row[c.key]">{{ cell(row, c.key) }}</slot>
          </td>
          <td v-if="$slots.actions" class="align-right"><slot name="actions" :row="row" /></td>
        </tr>
      </tbody>
    </table>
  </div>
</template>
<style scoped>
.o2-table-wrap{overflow-x:auto;border:1px solid var(--hairline);border-radius:var(--radius-card);background:var(--surface)}
.o2-table{width:100%;border-collapse:collapse;font-size:13px}
.o2-table th,.o2-table td{padding:var(--space-3) var(--space-4);border-bottom:1px solid var(--hairline);text-align:left;color:var(--ink-secondary)}
.o2-table th{background:var(--surface-2);font-weight:600;color:var(--ink)}
.o2-table tbody tr:last-child td{border-bottom:none}
.o2-table tbody tr:hover{background:var(--surface-2)}
.o2-table tbody tr.is-selected{background:var(--brand-soft)}
.o2-table__state{padding:var(--space-8);text-align:center;color:var(--ink-muted)}
.align-right{text-align:right}.align-center{text-align:center}
</style>
