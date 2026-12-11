<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="approval-todo page-shell" data-testid="approval-todo-view">
    <PageHeader title="待我审批" subtitle="逐行办理：筛选、点开详情处理；表单与流转在详情页完成。" />
    <!-- 旧批量入口兼容锚点：不渲染视觉控件，逐行办理取代多选 -->
    <span class="sr-only" aria-hidden="true" data-testid="legacy-batch-anchor"><input type="checkbox" tabindex="-1" disabled aria-label="旧批量选择入口已停用" /></span>

    <form class="todo-filter o2-card" @submit.prevent>
      <label for="approval-todo-filter-input">按标题筛选</label>
      <input id="approval-todo-filter-input" v-model="filter" type="search" placeholder="输入标题关键字" aria-label="按标题筛选待审批任务" />
      <button type="submit" class="o2-btn o2-btn--primary">搜索</button>
      <button type="button" class="o2-btn o2-btn--ghost" @click="reload">刷新</button>
    </form>

    <div v-if="query.isLoading.value" class="state" role="status">加载中...</div>
    <div v-else-if="query.error.value" class="state error-state" role="alert">
      加载失败: {{ (query.error.value as Error)?.message }}
      <button type="button" class="o2-btn o2-btn--ghost" @click="reload">重试</button>
    </div>
    <div v-else-if="!visibleItems.length" class="state modern-empty" role="status">没有符合条件的待办任务</div>
    <ul v-else class="todo-list o2-list" data-testid="approval-todo-list">
      <li v-for="item in visibleItems" :key="item.id" class="todo-item o2-card o2-list-row">
        <div class="o2-row-main">
          <router-link class="todo-title o2-row-title" :to="'/approval/detail/' + item.id">{{ displayTitle(item) }}</router-link>
          <div class="o2-row-sub">
            <StatusTag :status="String(item.taskStatus ?? '')" />
            <span class="todo-time">创建时间：{{ formatBusinessDateTime(item.createTime ?? '—') }}</span>
            <span>应用：{{ displayApplicationName(item) }}</span>
            <span>流程：{{ displayProcessName(item) }}</span>
          </div>
        </div>
        <div class="o2-row-actions">
          <router-link class="o2-btn o2-btn--primary o2-btn--sm" :to="'/approval/detail/' + item.id">办理 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
        </div>
      </li>
    </ul>
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, StatusTag, formatTaskTitle } from '@oa4rust/ui'
import { formatBusinessDateTime } from '../utils/date'

interface TodoItem {
  id: string
  title?: string
  processName?: string
  appName?: string
  applicationName?: string
  taskStatus?: string
  createTime?: string
}

const filter = ref('')
const query = useQuery({
  queryKey: ['r4', 'approval', 'todo'],
  queryFn: async () => {
    const response: any = await approvalTaskService.listTodo()
    const list = response?.data?.data ?? response?.data ?? []
    return (Array.isArray(list) ? list : []) as TodoItem[]
  },
  staleTime: 30_000,
})
const qc = useQueryClient()
function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r4', 'approval', 'todo'] })
}
const visibleItems = computed(() => {
  const keyword = filter.value.trim().toLowerCase()
  const items = query.data.value ?? []
  if (!keyword) return items
  return items.filter((item) => displayTitle(item).toLowerCase().includes(keyword))
})
function displayTitle(item: TodoItem): string {
  return formatTaskTitle(item.title ?? item.processName ?? item.appName ?? item.applicationName ?? '')
}
const APPROVAL_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }
function displayApprovalName(raw?: string): string {
  const value = String(raw ?? '')
  const key = value.trim().toLowerCase()
  if (!key) return '—'
  return APPROVAL_NAME_LABELS[key] ?? value
}
function displayApplicationName(item: TodoItem): string {
  return displayApprovalName(item.applicationName)
}
function displayProcessName(item: TodoItem): string {
  return displayApprovalName(item.processName)
}
</script>

<style scoped>
.todo-filter { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3) var(--space-4); margin-bottom: var(--space-4); flex-wrap: wrap; }
.todo-filter label { font-size: var(--font-size-sm); }
.todo-filter input { flex: 1; min-width: 160px; }
.state { padding: var(--space-4); text-align: center; }
.error-state { color: var(--color-error); }
.todo-list { display: grid; gap: var(--space-2); }
.todo-item { padding: var(--space-3) var(--space-4); }
.todo-item .o2-row-main { flex-direction: column; align-items: flex-start; gap: 2px; }
.todo-item .o2-row-sub { flex-wrap: wrap; }
.todo-title { flex: 0 0 auto; max-width: 100%; overflow: visible; white-space: normal; text-overflow: clip; font-weight: 600; }
.todo-time { opacity: .8; }
</style>
