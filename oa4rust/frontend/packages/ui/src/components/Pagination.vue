<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ page: number; pageSize: number; total: number | null }>()
const emit = defineEmits<{ 'update:page': [page: number]; 'update:pageSize': [size: number] }>()
/** 总数未知（信封未带 count/total）时不伪造页数，分页按钮保持禁用。 */
const totalPages = computed(() => (props.total === null ? 1 : Math.max(1, Math.ceil(props.total / props.pageSize))))
function go(p: number) {
  if (props.total !== null && p >= 1 && p <= totalPages.value) emit('update:page', p)
}
</script>
<template>
  <nav class="o2-pagination" aria-label="分页">
    <span class="o2-pagination__info">共 {{ total ?? '—' }} 条 · 第 {{ page }} / {{ totalPages }} 页</span>
    <button type="button" :disabled="total === null || page <= 1" @click="go(page - 1)">上一页</button>
    <button type="button" :disabled="total === null || page >= totalPages" @click="go(page + 1)">下一页</button>
    <select :value="pageSize" aria-label="每页条数" @change="emit('update:pageSize', Number(($event.target as HTMLSelectElement).value))"><option :value="10">10 条/页</option><option :value="20">20 条/页</option><option :value="50">50 条/页</option></select>
  </nav>
</template>
<style scoped>
.o2-pagination{display:flex;flex-wrap:wrap;align-items:center;justify-content:flex-end;gap:var(--space-2);margin-top:var(--space-4);font-size:13px;color:var(--ink-secondary)}
.o2-pagination__info{margin-right:auto}
.o2-pagination button,.o2-pagination select{min-height:var(--control-height-md);padding:var(--space-2) var(--space-4);border:1px solid var(--hairline);border-radius:var(--radius-full);background:var(--surface);color:var(--ink-secondary);font:inherit;cursor:pointer}
.o2-pagination button:disabled{opacity:.5;cursor:not-allowed}
</style>
