<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="workbench-today ai-page" data-testid="workbench-today-view">
    <header class="today-hero ai-panel glass-card">
      <div>
        <h1 data-testid="workbench-today-h1">今日概览</h1>
        <p class="today-subtitle">早上好，{{ user?.name ?? '用户' }}。这一屏只回答「我今天要做什么」。</p>
      </div>
      <span class="role-chip">{{ roleLabel }}</span>
    </header>

    <div v-if="loadError" class="error-banner" role="alert">
      <span>{{ loadError }}</span>
      <button type="button" class="btn-sm" @click="reload">重新加载</button>
    </div>

    <section class="today-cards" aria-label="今日任务卡片" data-testid="workbench-today-cards">
      <article
        v-for="card in cards"
        :key="card.key"
        class="today-card glass-card"
        :data-testid="'today-card-' + card.key"
      >
        <h2>{{ card.title }}</h2>
        <p class="today-card-value" :class="{ placeholder: card.value === null }">{{ card.value ?? '—' }}</p>
        <p class="today-card-hint">{{ card.hint }}</p>
        <router-link class="today-card-link" :to="card.to">{{ card.linkText }} →</router-link>
      </article>
    </section>

    <section v-if="noticeItems.length" class="notice-digest glass-card" aria-label="通知摘要">
      <h2>通知摘要</h2>
      <ul data-testid="workbench-today-notices">
        <li v-for="(item, i) in noticeItems" :key="i">{{ item }}</li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { useSession } from '@oa4rust/sdk'
import { workbenchService, contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'
import { describeListError } from './listQuery'

/** P1-01 四角色裁剪：按 whoami 的 roles 归一，未知角色收敛为员工视角。 */
type RoleKey = '员工' | '主管' | '管理员' | 'IT'
const session = useSession()
const user = computed(() => session.state.user ?? null)

function detectRole(roles: string[]): RoleKey {
  const normalized = roles.map((role) => role.toLowerCase())
  if (normalized.some((role) => role === 'admin' || role === 'administrator')) return '管理员'
  if (normalized.some((role) => role === 'it' || role === 'it_admin' || role === 'sysadmin')) return 'IT'
  if (normalized.some((role) => role === 'manager' || role === '主管')) return '主管'
  return '员工'
}
const roleLabel = computed<RoleKey>(() => detectRole(session.state.user?.roles ?? []))

/** 每角色只列该角色需要的卡片，绝不堆叠所有卡片。 */
const ROLE_CARDS: Record<RoleKey, string[]> = {
  '员工': ['todo', 'unread', 'started', 'notice', 'schedule'],
  '主管': ['todo', 'unread', 'notice', 'schedule', 'teamTodo', 'attendance'],
  '管理员': ['todo', 'unread', 'notice', 'pendingContent'],
  'IT': ['todo', 'unread', 'notice', 'systemHealth'],
}
const roleCards = computed<string[]>(() => ROLE_CARDS[roleLabel.value])

const todos = useQuery({
  queryKey: ['r4', 'workbench', 'todos'],
  queryFn: async () => {
    const response: any = await workbenchService.listMyTodos(1, 20)
    const list = response?.data?.data ?? response?.data ?? []
    return Array.isArray(list) ? list : []
  },
})
const unread = useQuery({
  queryKey: ['r4', 'workbench', 'unread'],
  queryFn: async () => {
    const response: any = await workbenchService.unreadCount()
    return typeof response?.data?.count === 'number' ? response.data.count : null
  },
  staleTime: 15_000,
})
const started = useQuery({
  queryKey: ['r4', 'workbench', 'started'],
  queryFn: async () => {
    const response: any = await workbenchService.countStarted()
    return typeof response?.data?.count === 'number' ? response.data.count : null
  },
})
const notices = useQuery({
  queryKey: ['r4', 'workbench', 'notices'],
  queryFn: async () => {
    const response: any = await workbenchService.listRecentMessages(5)
    const list = response?.data?.data ?? response?.data ?? []
    return Array.isArray(list) ? list : []
  },
})
const pendingContent = useQuery({
  queryKey: ['r4', 'workbench', 'pendingContent'],
  queryFn: async () => {
    const response: any = await contentCenterService.listForReview()
    const list = response?.data?.data ?? response?.data ?? []
    if (!Array.isArray(list)) return 0
    return list.filter((row: any) => {
      const status = String(row?.status ?? '')
      return status === 'draft' || status === ''
    }).length
  },
})

const loadError = computed(() => {
  const failed = [todos, unread, started, notices, pendingContent].find((query) => query.isError.value)
  return failed ? describeListError('今日概览数据加载失败', failed.error.value) : ''
})
const qc = useQueryClient()
function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r4', 'workbench'] })
}

type Card = { key: string; title: string; hint: string; to: string; linkText: string; value: number | null }
const CARD_META: Record<string, Omit<Card, 'key' | 'value'>> = {
  todo: { title: '待我处理', hint: '需要你处理的审批任务', to: '/app/approval/todo', linkText: '去处理' },
  unread: { title: '待阅消息', hint: '尚未阅读的即时消息', to: '/app/workbench/messages', linkText: '去阅读' },
  started: { title: '我发起的', hint: '我发起的流程进度', to: '/app/workbench/started', linkText: '去跟踪' },
  notice: { title: '通知摘要', hint: '最近消息通知', to: '/app/workbench/messages', linkText: '全部消息' },
  schedule: { title: '今日日程', hint: '今天的会议与安排', to: '/app/calendar', linkText: '查看日程' },
  teamTodo: { title: '团队待办摘要', hint: '团队维度请到组织与人员', to: '/app/org/team', linkText: '查看团队' },
  attendance: { title: '出勤异常', hint: '团队出勤情况', to: '/app/attendance', linkText: '查看考勤' },
  pendingContent: { title: '待审内容', hint: '内容中心待审核条目', to: '/app/content/review', linkText: '去审核' },
  systemHealth: { title: '系统运行摘要', hint: '系统运行与 operations', to: '/app/admin/operations', linkText: '查看' },
}
const cards = computed<Card[]>(() => {
  const values: Record<string, number | null> = {
    todo: todos.data.value ? todos.data.value.length : null,
    unread: typeof unread.data.value === 'number' ? unread.data.value : null,
    started: typeof started.data.value === 'number' ? started.data.value : null,
    notice: notices.data.value ? notices.data.value.length : null,
    pendingContent: typeof pendingContent.data.value === 'number' ? pendingContent.data.value : null,
  }
  return roleCards.value.map((key) => ({ key, ...CARD_META[key]!, value: values[key] ?? null }))
})

function noticeText(item: unknown): string {
  const row = item as Record<string, unknown>
  return String(row.title ?? row.content ?? row.text ?? row.subject ?? '一条新消息')
}
const noticeItems = computed(() => (notices.data.value ?? []).slice(0, 3).map(noticeText))
</script>

<style scoped>
.workbench-today { padding: 20px; max-width: 1180px; margin: 0 auto; }
.today-hero { display: flex; align-items: center; justify-content: space-between; padding: 20px 24px; margin-bottom: 18px; }
.today-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.today-subtitle { margin: 0; opacity: .8; }
.role-chip { border: 1px solid var(--primary, #3b82f6); border-radius: 999px; padding: 4px 12px; font-size: .85rem; }
.error-banner { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 10px 16px; margin-bottom: 16px; border: 1px solid var(--danger, #ef4444); border-radius: 8px; }
.today-cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 14px; }
.today-card { padding: 16px; min-height: 130px; }
.today-card h2 { font-size: 1rem; margin: 0 0 8px; }
.today-card-value { font-size: 1.9rem; font-weight: 700; margin: 0 0 6px; }
.today-card-value.placeholder { opacity: .45; }
.today-card-hint { font-size: .8rem; opacity: .7; margin: 0 0 10px; }
.today-card-link { font-size: .82rem; }
.notice-digest { margin-top: 18px; padding: 16px; }
.notice-digest h2 { font-size: 1rem; margin: 0 0 10px; }
.notice-digest ul { margin: 0; padding-left: 18px; }
</style>
