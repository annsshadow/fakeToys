<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="approval-todo ai-page" data-testid="approval-todo-view">
    <header class="todo-hero ai-panel glass-card">
      <h1>待我审批</h1>
      <p>只做一件事：筛选、批量选择、点开处理。表单与流转在详情页完成。</p>
    </header>

    <form class="todo-filter glass-card" @submit.prevent>
      <label for="approval-todo-filter-input">按标题筛选</label>
      <input
        id="approval-todo-filter-input"
        v-model="filter"
        type="search"
        placeholder="输入标题关键字"
        aria-label="按标题筛选待审批任务"
      />
      <button type="button" class="btn-sm" @click="reload">刷新</button>
    </form>

    <div v-if="query.isLoading.value" class="state">加载中...</div>
    <div v-else-if="query.error.value" class="state error-state" role="alert">
      加载失败: {{ (query.error.value as Error)?.message }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>
    <div v-else-if="!visibleItems.length" class="state modern-empty">没有符合条件的待办任务</div>
    <template v-else>
      <p class="batch-bar">
        已选 {{ selected.size }} 项
        <button type="button" class="btn-sm" :disabled="selected.size === 0" @click="openFirstSelected">处理选中项</button>
      </p>
      <ul class="todo-list" data-testid="approval-todo-list">
        <li v-for="item in visibleItems" :key="item.id" class="todo-item glass-card">
          <label class="todo-select">
            <input type="checkbox" :checked="selected.has(item.id)" :aria-label="'选择 ' + displayTitle(item)" @change="toggle(item.id)" />
            <span class="sr-only">选择</span>
          </label>
          <router-link class="todo-title" :to="'/app/approval/detail/' + item.id">{{ displayTitle(item) }}</router-link>
          <span v-if="item.createTime" class="todo-time">🕒 {{ item.createTime }}</span>
          <router-link class="btn-sm primary" :to="'/app/approval/detail/' + item.id">办理</router-link>
        </li>
      </ul>
    </template>
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

interface TodoItem {
  id: string
  title?: string
  processName?: string
  appName?: string
  applicationName?: string
  createTime?: string
}

const router = useRouter()
const filter = ref('')
const selected = ref<Set<string>>(new Set())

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
  const raw = String(item.title || item.processName || item.appName || item.applicationName || '').trim()
  if (!raw) return '未命名流程'
  return raw.replace(/^start:s*/i, '').trim()
}
function toggle(id: string): void {
  const next = new Set(selected.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  selected.value = next
}
function openFirstSelected(): void {
  const first = [...selected.value][0]
  if (first) void router.push('/app/approval/detail/' + first)
}
</script>

<style scoped>
.approval-todo { padding: 20px; max-width: 1080px; margin: 0 auto; }
.todo-hero { padding: 18px 24px; margin-bottom: 16px; }
.todo-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.todo-hero p { margin: 0; opacity: .8; }
.todo-filter { display: flex; align-items: center; gap: 10px; padding: 12px 16px; margin-bottom: 16px; }
.todo-filter label { font-size: .85rem; }
.todo-filter input { flex: 1; min-width: 160px; padding: 6px 10px; border: 1px solid var(--border, #d1d5db); border-radius: 6px; }
.state { padding: 20px; text-align: center; }
.error-state { color: var(--danger, #ef4444); }
.batch-bar { display: flex; align-items: center; gap: 12px; margin: 0 0 12px; }
.todo-list { list-style: none; margin: 0; padding: 0; display: grid; gap: 10px; }
.todo-item { display: flex; align-items: center; gap: 14px; padding: 14px 16px; }
.todo-select { display: flex; align-items: center; }
.todo-select input { width: 18px; height: 18px; }
.todo-title { flex: 1; }
.todo-time { font-size: .8rem; opacity: .7; }
.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; border: 0; }
</style>
