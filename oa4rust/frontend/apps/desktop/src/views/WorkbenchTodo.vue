<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="workbench-todo page-shell" data-testid="workbench-todo-view">
    <PageHeader title="我的待办" subtitle="一页聚合所有需要我处理的事：待我审批、待阅、抄送。筛选、排序、点开详情。">
      <template #notice><div data-testid="todo-data-note"><NoticeBar tone="info" text="数据源暂不提供截止时间；应用名称、活动名称若提供则按真实投影显示，缺失以 — 显示；列表行提供审批详情入口。" /></div></template>
      <template #actions><router-link class="o2-cta-link" to="/approval/todo">前往待我审批 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link></template>
    </PageHeader>
    <form class="workbench-todo-filter o2-card o2-searchbar" data-testid="workbench-todo-filter" @submit.prevent="onSearch">
      <span class="o2-searchbar__field">
        <label class="o2-searchbar__label" for="workbench-todo-keyword">按标题筛选</label>
        <input id="workbench-todo-keyword" v-model="keyword" type="search" placeholder="输入标题关键字" aria-label="按标题筛选我的待办" />
      </span>
      <span class="o2-searchbar__field o2-searchbar__field--compact">
        <label class="o2-searchbar__label" for="workbench-todo-sort-select">排序</label>
        <select id="workbench-todo-sort-select" v-model="sortBy" aria-label="我的待办排序方式">
          <option value="createTime">按创建时间</option><option value="title">按标题</option><option value="status">按状态</option>
        </select>
      </span>
      <span class="o2-searchbar__actions">
        <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">筛选</button>
        <span class="filter-hint">当前为前端筛选</span>
      </span>
    </form>
    <div class="workbench-todo-sort" data-testid="workbench-todo-sort">当前排序：{{ sortLabel }}</div>
    <AsyncState :loading="query.isLoading.value" :error="loadError" @retry="reload" />
    <EmptyState v-if="!query.isLoading.value && !query.error.value && !sortedTodos.length" title="暂无需要处理的事项" description="当前筛选条件下没有待办。" role="alert" />
    <ul v-else class="workbench-todo-list" data-testid="workbench-todo-list">
      <li v-for="row in sortedTodos" :key="row.id" class="workbench-todo-row o2-list-row o2-card" data-testid="workbench-todo-row" :data-status="row.status ?? ''" :data-task-status="row.taskStatus ?? ''" :data-job-id="row.jobId ?? ''">
        <div class="o2-row-main">
          <router-link v-if="detailPath(row)" class="o2-row-title" :to="detailPath(row)">{{ displayTitle(row.title) }}</router-link>
          <span v-else class="o2-row-title" :data-testid="'todo-no-detail-' + row.id">{{ displayTitle(row.title) }}</span>
          <StatusTag :status="row.status ?? ''" :toneMap="TODO_STATUS_TONES" />
        </div>
        <div class="o2-row-sub">
          <span>来源：{{ sourceLabel(row.source) }}</span>
          <span>应用：{{ displayApplicationName(row.applicationName) }}</span>
          <span>活动：{{ row.activityName || '—' }}</span>
          <span>截止：{{ row.dueTime || '—' }}</span>
        </div>
        <div class="o2-row-sub">
          <span>状态：<StatusTag :status="row.status ?? ''" /></span><span>创建：{{ row.createTime ? formatBusinessDateTime(row.createTime) : '—' }}</span><span>任务：<StatusTag v-if="row.taskStatus" :status="row.taskStatus" /><template v-else>—</template></span><span>流程标识：{{ row.jobId || '—' }}</span><span>当前节点：{{ row.currentNode || '—' }}</span>
        </div>
        <div class="o2-row-actions">
          <router-link v-if="detailPath(row)" class="o2-cta-link" :to="detailPath(row)">查看详情 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
        </div>
      </li>
    </ul>
    <Pagination :page="page" :page-size="pageSize" :total="totalCount" @update:page="page = $event" @update:page-size="onPageSizeChange($event)" />
  </div>
</template>

<script setup lang="ts">
import { workbenchService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, AsyncState, EmptyState, Pagination, StatusTag } from '@oa4rust/ui'
import { requireSuccess } from './envelopeGuard'
import { formatBusinessDateTime } from '../utils/date'
interface TodoRow { id: string; title?: string; source?: string; dueTime?: string; status?: string; work?: string; processName?: string; taskStatus?: string; createTime?: string; applicationName?: string; activityName?: string; jobId?: string; currentNode?: string }
const TODO_STATUS_TONES: Record<string, string> = { '待处理': 'warning', '已审批': 'success', '已退回': 'danger' }
const QUERY_KEY = ['r14', 'workbench', 'todo']
const keyword = ref(''); const appliedKeyword = ref(''); const sortBy = ref<'createTime' | 'title' | 'status'>('createTime'); const page = ref(1); const pageSize = ref(20)
const query = useQuery({
  queryKey: computed(() => [...QUERY_KEY, page.value, pageSize.value]),
  queryFn: async () => {
    const response: any = requireSuccess(await workbenchService.getMyTodos(page.value, pageSize.value))
    const list = response?.data?.data ?? response?.data ?? []
    const rows = (Array.isArray(list) ? list : []) as TodoRow[]
    // 服务端信封是 {data,type,message,date,spent,size,count,position}，没有 total：总数按 data.count → data.total → total → 根 count（真机单信封）回退，取不到才退本页行数。
    const rawTotal = response?.data?.count ?? response?.data?.total ?? response?.total ?? response?.count
    const total = typeof rawTotal === 'number' && Number.isFinite(rawTotal) ? rawTotal : rows.length
    return { rows: rows.map((row) => ({ ...row, source: row.source ?? row.processName ?? row.work, status: row.status ?? row.taskStatus ?? '待处理' })), total }
  }, staleTime: 30_000,
})
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: QUERY_KEY }) }
const loadError = computed(() => { const e = query.error.value; return e instanceof Error ? e.message : '' })
const visibleTodos = computed(() => {
  const items = query.data.value?.rows ?? []
  const matchKw = appliedKeyword.value.trim().toLowerCase()
  return matchKw ? items.filter((r) => String(r.title ?? '').toLowerCase().includes(matchKw)) : items
})
const totalCount = computed(() => query.data.value?.total ?? 0)
const sortedTodos = computed(() => { const rows = [...visibleTodos.value]; const key = sortBy.value; rows.sort((a, b) => String(a[key] ?? '').localeCompare(String(b[key] ?? ''))); return rows })
const sortLabel = computed(() => ({ createTime: '创建时间', title: '标题', status: '状态' })[sortBy.value])
function onSearch(): void { appliedKeyword.value = keyword.value; page.value = 1 }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
/** 后端 u2.rs:2266 把活动令牌拼进任务标题（format!("start:{title}")），展示层剥一次；未证实的令牌原样保留。 */
function stripActivityToken(title?: string): string {
  const text = String(title ?? '')
  const stripped = text.replace(/^start:/i, '')
  return stripped.trim() ? stripped : text
}
function displayTitle(title?: string): string { return stripActivityToken(title) }
function sourceLabel(source?: string): string {
  if (!source) return '未标注'
  if (/approve|approval|审批/i.test(source)) return '审批'
  if (/read|阅/i.test(source)) return '待阅'
  if (/cc|copy|抄送/i.test(source)) return '抄送'
  return source
}
const APPROVAL_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }
/** 应用名展示：机器键映射中文，空串/缺失回落破折号，未知非空与中文原值原样（语义与 t234/t236 一致）。 */
function displayApplicationName(raw?: string | null): string {
  const value = String(raw ?? '')
  const key = value.trim().toLowerCase()
  if (!key) return '—'
  return APPROVAL_NAME_LABELS[key] ?? value
}
function detailPath(row: TodoRow): string {
  if (!row.id) return ''
  return '/approval/detail/' + encodeURIComponent(row.id)
}
</script>
<style scoped>
.workbench-todo { max-width: 1180px; margin: 0 auto; }
.workbench-todo-filter { display: flex; align-items: flex-end; flex-wrap: wrap; gap: var(--space-3); padding: var(--space-3) var(--space-4); margin-bottom: var(--space-3); }
.workbench-todo-filter input { flex: 1; min-width: 160px; }
.filter-hint { display: inline-flex; align-items: center; min-height: 36px; font-size: var(--font-size-xs); color: var(--text-muted); }
.workbench-todo-sort { margin-bottom: var(--space-3); font-size: var(--font-size-sm); color: var(--text-secondary); }
.o2-row-sub :deep(.o2-status) { vertical-align: middle; }
</style>
