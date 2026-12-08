<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="workbench-todo" data-testid="workbench-todo-view">
    <PageHeader title="我的待办" subtitle="一页聚合所有需要我处理的事：待我审批、待阅、抄送。筛选、排序、点开详情。">
      <template #notice><div data-testid="todo-data-note"><NoticeBar tone="info" text="列表数据源暂不提供应用名称/活动名称/截止时间，相关列以 — 显示；当前仅审批类待办提供详情入口，待阅/抄送及未识别类型以「暂无详情入口」标注，避免错配跳转。" /></div></template>
      <template #actions><router-link class="link-chip" to="/approval/todo">前往待我审批 →</router-link></template>
    </PageHeader>

    <form class="workbench-todo-filter o2-card" data-testid="workbench-todo-filter" @submit.prevent="onSearch">
      <label for="workbench-todo-keyword">按标题筛选</label>
      <input id="workbench-todo-keyword" v-model="keyword" type="search" placeholder="输入标题关键字" aria-label="按标题筛选我的待办" />
      <button type="submit" class="btn-sm">筛选</button>
      <label for="workbench-todo-sort-select">排序</label>
      <select id="workbench-todo-sort-select" v-model="sortBy" aria-label="我的待办排序方式">
        <option value="createTime">按创建时间</option>
        <option value="title">按标题</option>
        <option value="status">按状态</option>
      </select>
      <span class="filter-hint">当前为前端筛选</span>
    </form>

    <div class="workbench-todo-sort" data-testid="workbench-todo-sort">当前排序：{{ sortLabel }}</div>
    <AsyncState :loading="query.isLoading.value" :error="loadError" @retry="reload" />
    <EmptyState v-if="!query.isLoading.value && !query.error.value && !sortedTodos.length" title="暂无需要处理的事项" description="当前筛选条件下没有待办。" role="alert" />
    <ul v-else class="workbench-todo-list" data-testid="workbench-todo-list">
      <li v-for="row in sortedTodos" :key="row.id" class="workbench-todo-row o2-card" data-testid="workbench-todo-row">
        <router-link v-if="detailPath(row)" class="todo-title" :to="'/approval/detail/' + row.id">{{ row.title }}</router-link>
        <span v-else class="todo-title todo-title--plain" :data-testid="'todo-no-detail-' + row.id">{{ row.title }}<em class="todo-no-detail">（暂无详情入口）</em></span>
        <span class="todo-source">来源：{{ sourceLabel(row.source) }}</span>
        <span class="todo-due">截止：{{ row.dueTime || '—' }}</span>
        <span class="todo-status">状态：{{ row.status }}</span>
        <span class="todo-time">创建：{{ row.createTime }}</span>
      </li>
    </ul>

    <Pagination :page="page" :page-size="pageSize" :total="totalCount ?? 0" @update:page="page = $event" @update:page-size="onPageSizeChange($event)" />
  </div>
</template>

<script setup lang="ts">
import { workbenchService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, AsyncState, EmptyState, Pagination } from '@oa4rust/ui'

interface TodoRow {
  id: string
  title?: string
  source?: string
  dueTime?: string
  status?: string
  work?: string
  processName?: string
  taskStatus?: string
  createTime?: string
}
const QUERY_KEY = ['r14', 'workbench', 'todo']
const keyword = ref('')
const appliedKeyword = ref('')
const sortBy = ref<'createTime' | 'title' | 'status'>('createTime')
const page = ref(1)
const pageSize = ref(20)
const query = useQuery({
  queryKey: computed(() => [...QUERY_KEY, page.value, pageSize.value]),
  queryFn: async () => {
    const response: any = await workbenchService.getMyTodos(page.value, pageSize.value)
    const list = response?.data?.data ?? response?.data ?? []
    const rows = (Array.isArray(list) ? list : []) as TodoRow[]
    const rawTotal = response?.data?.total ?? response?.total
    const total = typeof rawTotal === 'number' && Number.isFinite(rawTotal) ? rawTotal : null
    return { rows: rows.map((row) => ({ ...row, source: row.source ?? row.processName ?? row.work, status: row.status ?? row.taskStatus ?? '待处理' })), total }
  },
  staleTime: 30_000,
})
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: QUERY_KEY }) }
const loadError = computed(() => { const e = query.error.value; return e instanceof Error ? e.message : '' })
const visibleTodos = computed(() => {
  const items = query.data.value?.rows ?? []
  const matchKw = (row: TodoRow) => !appliedKeyword.value.trim() || String(row.title ?? '').toLowerCase().includes(appliedKeyword.value.trim().toLowerCase())
  return items.filter(matchKw)
})
const totalCount = computed(() => query.data.value?.total ?? null)
const hasNext = computed(() => {
  const total = totalCount.value
  const count = query.data.value?.rows.length ?? 0
  return total !== null ? page.value * pageSize.value < total : count >= pageSize.value
})
const sortedTodos = computed(() => {
  const rows = [...visibleTodos.value]
  const key = sortBy.value
  rows.sort((a, b) => String(a[key] ?? '').localeCompare(String(b[key] ?? '')))
  return rows
})
const sortLabel = computed(() => ({ createTime: '创建时间', title: '标题', status: '状态' })[sortBy.value])
function onSearch(): void { appliedKeyword.value = keyword.value; page.value = 1 }
function prevPage(): void { if (page.value > 1) page.value -= 1 }
function nextPage(): void { if (hasNext.value) page.value += 1 }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
function sourceLabel(source?: string): string {
  if (!source) return '未标注'
  if (/approve|approval|审批/i.test(source)) return '审批'
  if (/read|阅/i.test(source)) return '待阅'
  if (/cc|copy|抄送/i.test(source)) return '抄送'
  return source
}
function detailPath(row: TodoRow): string {
  const source = String(row.source ?? '')
  const isRead = /read|阅/i.test(source)
  const isCc = /cc|copy|抄送/i.test(source)
  const isApproval = /approve|approval|审批/i.test(source)
  if (!isRead && !isCc && isApproval) return '/approval/detail/' + encodeURIComponent(row.id)
  return ''
}
</script>
<style scoped>
.workbench-todo{padding:var(--spacing-page);max-width:1080px;margin:0 auto}
.workbench-todo-filter{display:flex;align-items:center;flex-wrap:wrap;gap:var(--space-3);padding:var(--space-3) var(--space-4);margin-bottom:var(--space-3)}
.workbench-todo-filter input{flex:1;min-width:160px;padding:var(--space-2) var(--space-3);border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface-2);color:var(--ink)}
.filter-hint{font-size:12px;color:var(--ink-muted)}
.workbench-todo-sort{margin-bottom:var(--space-3);font-size:13px;color:var(--ink-secondary)}
.workbench-todo-list{list-style:none;margin:0;padding:0;display:grid;gap:var(--space-3)}
.workbench-todo-row{display:flex;flex-wrap:wrap;align-items:center;gap:var(--space-3);padding:var(--space-3) var(--space-4)}
.todo-title{font-weight:600;color:var(--brand)}
.todo-title--plain{color:var(--ink)}
.todo-no-detail{color:var(--ink-muted);font-style:normal;font-size:12px;font-weight:400}
.todo-source,.todo-due,.todo-status,.todo-time{font-size:13px;color:var(--ink-secondary)}
.link-chip{display:inline-block;padding:var(--space-2) var(--space-3);border:1px solid var(--hairline);border-radius:var(--radius-sm);color:var(--brand);text-decoration:none;font-size:13px}
.btn-sm{padding:var(--space-2) var(--space-3);border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--brand);color:var(--surface);cursor:pointer}
</style>
