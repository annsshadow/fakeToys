<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="workbench-todo ai-page" data-testid="workbench-todo-view">
    <header class="todo-hero ai-panel glass-card">
      <h1>我的待办</h1>
      <p>一页聚合所有需要我处理的事：待我审批、待阅、抄送。筛选、排序、点开详情。</p>
      <p class="todo-data-note" data-testid="todo-data-note">列表数据源暂不提供应用名称/活动名称/截止时间，相关列以 — 显示；当前仅审批类待办提供详情入口，待阅/抄送及未识别类型以「暂无详情入口」标注，避免错配跳转。</p>
    </header>

    <form class="workbench-todo-filter glass-card" data-testid="workbench-todo-filter" @submit.prevent="onSearch">
      <label for="workbench-todo-keyword">按标题筛选</label>
      <input id="workbench-todo-keyword" v-model="keyword" type="search" placeholder="输入标题关键字" aria-label="按标题筛选我的待办" />
      <button type="submit" class="btn-sm">筛选</button>
      <label for="workbench-todo-sort-select">排序</label>
      <select id="workbench-todo-sort-select" v-model="sortBy" aria-label="我的待办排序方式">
        <option value="createTime">按创建时间</option>
        <option value="title">按标题</option>
        <option value="status">按状态</option>
      </select>
    </form>

    <div class="workbench-todo-sort" data-testid="workbench-todo-sort">当前排序：{{ sortLabel }}</div>
    <div v-if="query.isLoading.value" class="state">加载中...</div>
    <div v-else-if="query.error.value" class="state error-state" role="alert">
      加载失败: {{ (query.error.value as Error)?.message }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>
    <div v-else-if="!sortedTodos.length" class="state modern-empty" role="alert">暂无需要处理的事项</div>
    <ul v-else class="workbench-todo-list" data-testid="workbench-todo-list">
      <li v-for="row in sortedTodos" :key="row.id" class="workbench-todo-row" data-testid="workbench-todo-row">
        <router-link v-if="detailPath(row)" class="todo-title" :to="'/app/approval/detail/' + row.id">{{ row.title }}</router-link>
        <span v-else class="todo-title todo-title--plain" :data-testid="'todo-no-detail-' + row.id">{{ row.title }}<em class="todo-no-detail">（暂无详情入口）</em></span>
        <span class="todo-source">来源：{{ sourceLabel(row.source) }}</span>
        <span class="todo-due">截止：{{ row.dueTime || '—' }}</span>
        <span class="todo-status">状态：{{ row.status }}</span>
        <span class="todo-time">创建：{{ row.createTime }}</span>
      </li>
    </ul>

    <div class="workbench-todo-pagination" data-testid="workbench-todo-pagination">
      <button type="button" class="btn-sm" :disabled="page <= 1" @click="prevPage">上一页</button>
      <span class="todo-page-info">第 {{ page }} 页<span v-if="totalCount !== null"> · 共 {{ totalCount }} 条</span></span>
      <button type="button" class="btn-sm" :disabled="!hasNext" @click="nextPage">下一页</button>
      <label for="workbench-todo-page-size">每页</label>
      <select id="workbench-todo-page-size" v-model.number="pageSize" @change="onPageSizeChange" aria-label="我的待办每页条数">
        <option :value="10">10</option>
        <option :value="20">20</option>
        <option :value="50">50</option>
      </select>
    </div>
  </div>
</template>

<script setup lang="ts">
import { workbenchService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

interface TodoRow {
  id: string
  title?: string
  source?: string
  dueTime?: string
  status?: string
  // R47b：真实分页端点仅回 6 字段（id/work/title/processName/taskStatus/createTime），按名消费，禁位置拆分。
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
  // R2-A：页码/每页进入 queryKey，翻页与改每页条数均触发真实端点重新请求；
  // 保留 ['r14','workbench','todo'] 前缀，兼容 ApprovalTaskDetail 的 invalidateQueries 前缀匹配。
  queryKey: computed(() => [...QUERY_KEY, page.value, pageSize.value]),
  queryFn: async () => {
    const response: any = await workbenchService.getMyTodos(page.value, pageSize.value)
    const list = response?.data?.data ?? response?.data ?? []
    const rows = (Array.isArray(list) ? list : []) as TodoRow[]
    // 总数仅在端点按名回传数字时消费，否则为 null（不编造）。
    const rawTotal = response?.data?.total ?? response?.total
    const total = typeof rawTotal === 'number' && Number.isFinite(rawTotal) ? rawTotal : null
    return {
      rows: rows.map((row) => ({
        ...row,
        source: row.source ?? row.processName ?? row.work,
        status: row.status ?? row.taskStatus ?? '待处理',
      })),
      total,
    }
  },
  staleTime: 30_000,
})
const qc = useQueryClient()
function reload(): void {
  void qc.invalidateQueries({ queryKey: QUERY_KEY })
}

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
function onSearch(): void {
  appliedKeyword.value = keyword.value
  page.value = 1
}
function prevPage(): void {
  if (page.value > 1) page.value -= 1
}
function nextPage(): void {
  if (hasNext.value) page.value += 1
}
function onPageSizeChange(): void {
  page.value = 1
}
function sourceLabel(source?: string): string {
  if (!source) return '未标注'
  if (/approve|approval|审批/i.test(source)) return '审批'
  if (/read|阅/i.test(source)) return '待阅'
  if (/cc|copy|抄送/i.test(source)) return '抄送'
  return source
}
// R2-A H1 诚实降级：仅明确为审批类时才用已注册的「审批任务详情」路由；
// 待阅/抄送及无法识别类型者无对应详情路由，返回空串由模板展示「暂无详情入口」，不制造错配跳转。
function detailPath(row: TodoRow): string {
  const source = String(row.source ?? '')
  const isRead = /read|阅/i.test(source)
  const isCc = /cc|copy|抄送/i.test(source)
  const isApproval = /approve|approval|审批/i.test(source)
  if (!isRead && !isCc && isApproval) {
    return `/app/approval/detail/${encodeURIComponent(row.id)}`
  }
  return ''
}
</script>

<style scoped>
.workbench-todo { padding: var(--spacing-page); max-width: 1080px; margin: 0 auto; }
.todo-hero { padding: 18px 24px; margin-bottom: 16px; }
.todo-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.todo-hero p { margin: 0; opacity: .8; }
.workbench-todo-filter { display: flex; align-items: center; gap: 10px; padding: 12px 16px; margin-bottom: 10px; }
.workbench-todo-filter input { flex: 1; min-width: 160px; padding: 6px 10px; border: 1px solid var(--hairline); border-radius: 6px; }
.workbench-todo-sort { margin-bottom: 12px; font-size: .85rem; opacity: .75; }
.workbench-todo-pagination { display: flex; align-items: center; gap: 10px; margin-top: 16px; font-size: .85rem; }
.todo-page-info { opacity: .8; }
.todo-no-detail { color: var(--ink-muted); font-style: normal; font-size: .8rem; font-weight: 400; }
.state { padding: 20px; text-align: center; }
.error-state { color: var(--color-danger); }
.workbench-todo-list { list-style: none; margin: 0; padding: 0; display: grid; gap: 10px; }
.workbench-todo-row { display: flex; align-items: center; gap: 14px; padding: 14px 16px; }
.todo-title { font-weight: 600; }
.todo-title--plain { color: var(--ink); }
.todo-source, .todo-due, .todo-status { font-size: .85rem; opacity: .85; }
</style>
