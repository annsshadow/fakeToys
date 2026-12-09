<script setup lang="ts">
const props = defineProps<{ page: number; pageSize: number; total: number }>()
const emit = defineEmits<{ 'update:page': [page: number]; 'update:pageSize': [size: number] }>()
function go(p: number) { if (p >= 1 && p <= Math.max(1, Math.ceil(props.total / props.pageSize))) emit('update:page', p) }
</script>
<template>
  <nav class="o2-pagination" aria-label="分页">
    <span class="o2-pagination__info">共 {{ total }} 条 · 第 {{ page }} / {{ Math.max(1, Math.ceil(total / pageSize)) }} 页</span>
    <button type="button" :disabled="page <= 1" @click="go(page - 1)">上一页</button>
    <button type="button" :disabled="page >= Math.ceil(total / pageSize)" @click="go(page + 1)">下一页</button>
    <select :value="pageSize" aria-label="每页条数" @change="emit('update:pageSize', Number(($event.target as HTMLSelectElement).value))"><option :value="10">10 条/页</option><option :value="20">20 条/页</option><option :value="50">50 条/页</option></select>
  </nav>
</template>
<style scoped>
.o2-pagination{display:flex;flex-wrap:wrap;align-items:center;justify-content:flex-end;gap:var(--space-2);margin-top:var(--space-4);font-size:13px;color:var(--ink-secondary)}
.o2-pagination__info{margin-right:auto}
.o2-pagination button,.o2-pagination select{min-height:var(--control-height-md);padding:var(--space-2) var(--space-4);border:1px solid var(--hairline);border-radius:var(--radius-full);background:var(--surface);color:var(--ink-secondary);font:inherit;cursor:pointer}
.o2-pagination button:disabled{opacity:.5;cursor:not-allowed}
</style>
