<script setup lang="ts">
const props = withDefaults(defineProps<{ status: string; toneMap?: Record<string, string>; labelMap?: Record<string, string> }>(), {})
const DEFAULT_TONES: Record<string, string> = { draft: 'neutral', pending: 'warn', processing: 'warn', published: 'success', completed: 'success', done: 'success', canceled: 'danger', rejected: 'danger', error: 'danger' }
const DEFAULT_LABELS: Record<string, string> = { draft: '草稿', pending: '待处理', processing: '处理中', published: '已发布', completed: '已完成', complete: '已完成', done: '已完成', canceled: '已取消', cancelled: '已取消', rejected: '已退回', error: '异常', active: '生效中', inactive: '已停用', disabled: '已停用', enabled: '已启用', deleted: '已删除', suspended: '已挂起' }
function tone(): string { const t = props.toneMap?.[props.status] ?? DEFAULT_TONES[props.status] ?? 'neutral'; return t === 'warning' ? 'warn' : t }
function label(): string {
  const key = props.status.trim().toLowerCase()
  const explicit = props.labelMap?.[props.status] ?? props.labelMap?.[key]
  if (explicit !== undefined) return explicit
  return DEFAULT_LABELS[key] ?? props.status
}
</script>
<template>
  <span class="o2-status" :class="'o2-status--' + tone()">{{ label() }}</span>
</template>
<style scoped>
.o2-status{display:inline-block;padding:2px 10px;border-radius:999px;font-size:12px;line-height:1.6;background:var(--surface-2);color:var(--ink-secondary)}
.o2-status--success{background:var(--brand-soft);color:var(--success)}
.o2-status--warn{background:var(--brand-soft);color:var(--color-warning)}
.o2-status--danger{background:var(--brand-soft);color:var(--danger)}
</style>
