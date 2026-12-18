<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="workbench-today page-shell" data-testid="workbench-today-view">
    <header class="today-hero o2-card">
      <div>
        <h1 data-testid="workbench-today-h1">今日概览</h1>
        <p class="today-subtitle">早上好，{{ user?.name ?? '用户' }}。这一屏只回答「我今天要做什么」。</p>
      </div>
      <span class="o2-btn o2-btn--ghost">{{ roleLabel }}</span>
    </header>

    <div v-if="loadError" class="mc-error-banner" role="alert">
      <span>{{ loadError }}</span>
      <button type="button" class="o2-btn o2-btn--sm" @click="reload">重新加载</button>
    </div>

    <section class="today-cards" aria-label="今日任务卡片" data-testid="workbench-today-cards">
      <article v-for="card in cards" :key="card.key" class="today-card o2-card" :data-testid="'today-card-' + card.key">
        <h2>{{ card.title }}</h2>
        <p class="today-card-value" :class="{ placeholder: card.value === null }">{{ card.value ?? '—' }}</p>
        <p class="today-card-hint">{{ card.hint }}</p>
        <router-link class="o2-cta-link" :to="card.to">{{ card.linkText }} <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
      </article>
    </section>

    <section v-if="noticeItems.length" class="notice-digest o2-card" aria-label="近期消息">
      <h2>近期消息</h2>
      <NoticeBar tone="info" text="消息内容与发送人按真实信息展示" />
      <ul class="o2-list" data-testid="workbench-today-notices">
        <li v-for="(item, i) in noticeItems" :key="i" class="o2-list-row">
          <div class="o2-row-main"><span class="o2-row-title">{{ item.content }}</span></div>
          <div class="o2-row-sub"><span>{{ item.sender ?? '—' }}</span><span>{{ item.createTime ? formatBusinessDateTime(item.createTime) : '—' }}</span></div>
        </li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { useSession } from '@oa4rust/sdk/vue'
import { NoticeBar } from '@oa4rust/ui'
import { workbenchService, contentCenterService, approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'
import { describeListError } from './listQuery'
import { formatBusinessDateTime } from '../utils/date'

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
const ROLE_CARDS: Record<RoleKey, string[]> = {
  '员工': ['todo', 'unread', 'started', 'notice', 'schedule'],
  '主管': ['todo', 'unread', 'notice', 'schedule', 'teamTodo', 'attendance'],
  '管理员': ['todo', 'unread', 'notice', 'pendingContent'],
  'IT': ['todo', 'unread', 'notice', 'systemHealth'],
}
const roleCards = computed<string[]>(() => ROLE_CARDS[roleLabel.value])
// R613：后端 task/list/my/paging 的 legacy_success 信封里已带真实总数 COUNT(*)，
// 之前 queryFn 只回数组，导致「待我处理」卡把当前页行数（≤20）当总数显示。
// 这里同时返回 rows 与 total：total 按 count → data.total → 根 total → 根 count 四层回退
// （真机后端是单信封 { data: [数组], count }，count 与 data 平级，必须兜住 r.count），
// 取不到数字时置 null（卡片保留占位符「—」），绝不把 rows.length 冒充成总数。
const todos = useQuery({
  queryKey: ['r4', 'workbench', 'todos'],
  queryFn: async () => {
    const r: any = await workbenchService.listMyTodos(1, 20)
    const raw = r?.data?.data ?? r?.data ?? []
    const rows = Array.isArray(raw) ? raw : []
    const total = r?.data?.count ?? r?.data?.total ?? r?.total ?? r?.count
    return { rows, total: typeof total === 'number' && Number.isFinite(total) ? total : null }
  },
})
/** 待办卡每页条数：与 listMyTodos(1, 20) 的 20 一致。 */
const TODO_PAGE_SIZE = 20
/**
 * 待办卡数字：信封带 count 时用真值；缺 count 时，**整页满**只能证明「至少一页」，
 * 显示 `20+`（而不是把页长冒充成精确总数，也不是显示一个看起来精确的 20）；
 * 连一页都没满时无法判断总数，保持占位 `null`（渲染成「—」）。
 */
function todoCardValue(state?: { rows: unknown[]; total: number | null }): number | string | null {
  if (!state) return null
  if (state.total !== null) return state.total
  return state.rows.length >= TODO_PAGE_SIZE ? `${TODO_PAGE_SIZE}+` : null
}
const unread = useQuery({ queryKey: ['r4', 'workbench', 'unread'], queryFn: async () => { const r: any = await workbenchService.unreadCount(); return typeof r?.data?.count === 'number' ? r.data.count : null }, staleTime: 15_000 })
// t402：`workbenchService.countStarted()` 打的是 /work/count/currentperson，而后端
// /work/count/{credential} 把 credential 当 xcreatorPerson 直接进 SQL（work.rs:32-46），
// 于是恒为 0（除非真有人叫 currentperson）。改用同一权威数据源：我发起的 work 分页端点
// 的 legacy 信封 count（approvalTaskService.listStarted 已包该端点）。
const started = useQuery({ queryKey: ['r4', 'workbench', 'started'], queryFn: async () => { const r: any = await approvalTaskService.listStarted(); const total = r?.data?.count ?? r?.count ?? r?.data?.total; return typeof total === 'number' && Number.isFinite(total) ? total : null } })
const notices = useQuery({ queryKey: ['r4', 'workbench', 'notices'], queryFn: async () => { const r: any = await workbenchService.listRecentMessages(5); const l = r?.data?.data ?? r?.data ?? []; return Array.isArray(l) ? l : [] } })
const pendingContent = useQuery({ queryKey: ['r4', 'workbench', 'pendingContent'], queryFn: async () => { const r: any = await contentCenterService.listForReview(); const l = r?.data?.data ?? r?.data ?? []; if (!Array.isArray(l)) return 0; return l.filter((row: any) => { const s = String(row?.status ?? ''); return s === 'draft' || s === '' }).length } })
const loadError = computed(() => { const f = [todos, unread, started, notices, pendingContent].find((q) => q.isError.value); return f ? describeListError('今日概览数据加载失败', f.error.value) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r4', 'workbench'] }) }
type Card = { key: string; title: string; hint: string; to: string; linkText: string; value: number | string | null }
const CARD_META: Record<string, Omit<Card, 'key' | 'value'>> = {
  todo: { title: '待我处理', hint: '需要你处理的审批任务', to: '/approval/todo', linkText: '去处理' },
  unread: { title: '待阅消息', hint: '尚未阅读的即时消息', to: '/workbench/messages', linkText: '去阅读' },
  started: { title: '我发起的', hint: '我发起的流程进度', to: '/approval/started', linkText: '去跟踪' },
  notice: { title: '近期消息', hint: '最近消息', to: '/workbench/messages', linkText: '全部消息' },
  schedule: { title: '今日日程', hint: '今天的会议与安排', to: '/calendar', linkText: '查看日程' },
  teamTodo: { title: '团队待办摘要', hint: '团队维度请到组织与人员', to: '/org/team', linkText: '查看团队' },
  attendance: { title: '出勤异常', hint: '团队出勤情况', to: '/attendance', linkText: '查看考勤' },
  pendingContent: { title: '待审内容', hint: '内容中心待审核条目', to: '/content/review', linkText: '去审核' },
  systemHealth: { title: '日志与审计摘要', hint: '系统日志与审计记录', to: '/admin/log-viewer', linkText: '查看' },
}
const cards = computed<Card[]>(() => {
  const values: Record<string, number | string | null> = {
    todo: todoCardValue(todos.data.value),
    unread: typeof unread.data.value === 'number' ? unread.data.value : null,
    started: typeof started.data.value === 'number' ? started.data.value : null,
    notice: notices.data.value ? notices.data.value.length : null,
    pendingContent: typeof pendingContent.data.value === 'number' ? pendingContent.data.value : null,
  }
  return roleCards.value.map((key) => ({ key, ...CARD_META[key]!, value: values[key] ?? null }))
})
function noticeText(item: unknown): string { const row = item as Record<string, unknown>; return String(row.title ?? row.content ?? row.text ?? row.subject ?? String(row.id ?? '')) }
const noticeItems = computed(() => (notices.data.value ?? []).slice(0, 3).map((row: any) => ({ content: noticeText(row), sender: row.sender ?? row.senderName ?? row.from ?? null, createTime: row.createTime ?? null })))
</script>

<style scoped>
.workbench-today { max-width: 1180px; margin: 0 auto; }
.today-hero { display: flex; align-items: center; justify-content: space-between; margin-bottom: var(--space-4); }
/* 与全站 .view-header h1 同档：20px/700，不再单独放大到 2xl */
.today-hero h1 { margin: 0 0 var(--space-2); font-size: 20px; font-weight: 700; }
.today-subtitle { margin: 0; color: var(--text-secondary); }
.mc-error-banner { display: flex; gap: var(--space-3); padding: var(--space-3) var(--space-4); margin-bottom: var(--space-4); border: 1px solid var(--color-error); border-radius: var(--radius-md); }
.today-cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: var(--space-4); }
.today-card { min-height: 130px; }
.today-card h2 { font-size: var(--font-size-md); margin: 0 0 var(--space-2); }
.today-card-value { font-size: var(--font-size-3xl); font-weight: var(--font-weight-bold); margin: 0 0 var(--space-2); }
.today-card-value.placeholder { color: var(--text-muted); }
.today-card-hint { font-size: var(--font-size-sm); color: var(--text-secondary); margin: 0 0 var(--space-3); }
.notice-digest { margin-top: var(--space-4); }
.notice-digest h2 { font-size: var(--font-size-md); margin: 0 0 var(--space-3); }
</style>
