<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="dashboard ai-page ai-page-dashboard" data-testid="dashboard-business-view">
    <header class="welcome-bar glass-card ai-panel" data-testid="dashboard-welcome">
      <div class="welcome-text">
        <h1 class="welcome-heading ai-gradient-text" data-testid="dashboard-h1"><span class="greeting">早安，</span><span class="user-name">{{ user?.name ?? '用户' }}</span></h1>
        <span class="welcome-msg">欢迎回来，今天的工作从这里开始</span>
      </div>
      <div class="datetime">
        <div class="time">{{ currentTime }}</div>
        <div class="date">{{ currentDate }}</div>
      </div>
    </header>

    <div v-if="countError" class="error-banner stats-error">
      <span class="error-text">{{ countError }}</span>
      <button type="button" class="retry-btn" data-testid="dashboard-overview-retry" @click="reloadCounts">重新加载</button>
    </div>
    <div class="stats-grid" data-testid="dashboard-overview">
      <div v-for="s in stats" :key="s.label" class="stat-card glass-card" :style="{ '--glow': s.color }">
        <div class="stat-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path v-for="(d, i) in iconPaths[s.icon]" :key="i" :d="d" /></svg></div>
        <div class="stat-value" :class="{ 'stat-placeholder': s.value === null }">{{ s.value ?? null }}</div>
        <div class="stat-label">{{ s.label }}</div>
        <div class="stat-trend" :class="s.trendDir">{{ s.trendText }}</div>
        <div class="stat-distribution" :style="{ '--bar-color': s.color }" :aria-label="s.label + ' 占比'">
          <span class="stat-bar" :style="{ width: (statDistribution[s.label] ?? 0) + '%' }"></span>
        </div>
      </div>
    </div>

    <section class="quick-access-section glass-card" data-testid="dashboard-quick-section">
      <div class="panel-header">
        <h2>快捷入口</h2>
        <span class="quick-hint">常用功能一键直达</span>
      </div>
      <div class="quick-access" data-testid="dashboard-quick-grid">
        <router-link
          v-for="app in quickApps"
          :key="app.id"
          :to="app.path"
          class="quick-card"
          :data-testid="'dashboard-quick-' + app.id"
        >
          <span class="quick-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path v-for="(d, i) in iconPaths[app.icon]" :key="i" :d="d" /></svg></span>
          <span class="quick-label">{{ app.label }}</span>
        </router-link>
      </div>
    </section>

    <section class="todo-section glass-card" data-testid="dashboard-todo-section">
      <div class="panel-header">
        <h2>我的待办</h2>
        <router-link to="/app/approval/todo" class="panel-more" data-testid="dashboard-todo-more">查看全部</router-link>
      </div>
      <div v-if="pendingLoading" class="loading-state">
        <div v-for="i in 3" :key="i" class="skeleton-row"></div>
      </div>
      <div v-else-if="pendingItems.length === 0 && pendingError" class="empty-state">
        <p class="error-text">{{ pendingError }}</p>
        <button type="button" class="retry-btn" data-testid="dashboard-todo-retry" @click="loadPending">重新加载待办</button>
      </div>
      <div v-else-if="pendingItems.length === 0" class="empty-state">
        <p>暂无待办，去流程中心发起</p>
        <router-link to="/app/process" class="empty-cta" data-testid="dashboard-todo-empty-cta">去发起流程</router-link>
      </div>
      <ul v-else class="item-list" data-testid="dashboard-todo-list">
        <li v-for="item in pendingItems" :key="item.id" class="pending-item">
          <div class="pending-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path v-for="(d, i) in iconPaths.clipboard" :key="i" :d="d" /></svg></div>
          <div class="pending-info">
            <div class="pending-title">{{ displayTodoTitle(item.title, item.processName) }}</div>
            <div class="pending-meta"><span v-if="foldRawKeySubtext(item.title)" class="raw-key-subtext">{{ foldRawKeySubtext(item.title) }}</span>{{ item.appName || '' }}{{ item.appName && item.createTime ? ' · ' : '' }}{{ fmtTime(item.createTime) }}</div>
          </div>
          <button type="button" class="handle-btn" data-testid="dashboard-todo-handle" @click="navigateTo('/app/approval/detail/'+item.id)">去处理</button>
        </li>
      </ul>
    </section>

    <section class="schedule-section glass-card" data-testid="dashboard-schedule-section">
      <div class="panel-header">
        <h2>今日日程</h2>
        <router-link to="/app/calendar" class="panel-more" data-testid="dashboard-schedule-more">打开日历</router-link>
      </div>
      <p class="section-subtitle">{{ currentDate }} · 今日时间安排</p>
      <div class="schedule-grid" data-testid="dashboard-schedule-grid">
        <div v-if="scheduleLoading" class="empty-state">日程加载中…</div>
        <div v-else-if="scheduleItems.length === 0" class="empty-state">
          <p>暂无日程安排</p>
          <router-link to="/app/calendar" class="empty-cta">去日历添加</router-link>
        </div>
        <div v-else class="schedule-slots">
          <div v-for="item in scheduleItems" :key="item.id" class="schedule-slot">
            <span class="slot-time">{{ item.time }}</span>
            <span class="slot-desc">{{ item.title }}</span>
          </div>
        </div>
      </div>
    </section>

    <section class="notice-section glass-card" data-testid="dashboard-notice-section">
      <div class="panel-header">
        <h2>通知公告</h2>
        <div class="notice-actions">
          <button type="button" class="panel-more" data-testid="dashboard-notice-refresh" @click="loadRecent">刷新通知</button>
          <router-link to="/app/bbs" class="panel-more" data-testid="dashboard-notice-more">查看全部</router-link>
        </div>
      </div>
      <div v-if="recentLoading" class="loading-state"><div class="skeleton-row"></div></div>
      <ul v-else class="recent-list" data-testid="dashboard-notice-list">
        <li v-for="(item, i) in recentItems" :key="i" class="recent-item">
          <span class="recent-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path v-for="(d, i) in iconPaths[item.icon]" :key="i" :d="d" /></svg></span>
          <span class="recent-text">{{ item.text }}</span>
          <span class="recent-time">{{ item.time }}</span>
        </li>
      </ul>
      <div v-if="!recentLoading && recentItems.length === 0" class="empty-state"><p>暂无通知公告</p></div>
    </section>
  </div>
</template>

<script setup lang="ts">
import { api, useSession } from '@oa4rust/sdk'
import { workbenchService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { formatServerDateTime } from '../utils/date'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import { displayTodoTitle, foldRawKeySubtext } from '../utils/processTitle'
import { describeListError } from './listQuery'

const router = useRouter()
const session = useSession()
const user = computed(() => session.state.user ?? null)
const currentTime = ref('')
const currentDate = ref('')

let timer: ReturnType<typeof setInterval>

function updateTime(): void {
  const now = new Date()
  currentTime.value = now.toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })
  currentDate.value = now.toLocaleDateString('zh-CN', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    weekday: 'long',
  })
}

onMounted(() => {
  updateTime()
  timer = setInterval(updateTime, 1000)
})
onUnmounted(() => clearInterval(timer))

const iconPaths: Record<string, string[]> = {
  clipboard: ['M9 4h6a2 2 0 0 1 2 2v1h1a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1V6a2 2 0 0 1 2-2Z', 'M9 6h6v3H9z'],
  message: ['M21 15a4 4 0 0 1-4 4H8l-5 3V7a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4Z'],
  check: ['M20 6 9 17l-5-5'],
  calendar: ['M7 3v3M17 3v3M3 9h18M5 5h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z'],
  building: ['M4 21V5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v16M16 9h2a2 2 0 0 1 2 2v10M2 21h20M8 7h4M8 11h4M8 15h4'],
  users: ['M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2', 'M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8Z', 'M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75'],
  folder: ['M3 7a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z'],
  chat: ['M21 11.5a8.38 8.38 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.38 8.38 0 0 1-3.8-.9L3 21l1.9-5.7a8.38 8.38 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.38 8.38 0 0 1 3.8-.9h.5a8.48 8.48 0 0 1 8 8Z'],
  sparkles: ['M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9Z', 'M19 17l.7 1.8L21.5 19.5l-1.8.7L19 22l-.7-1.8-1.8-.7 1.8-.7Z'],
}

const quickApps = [
  { id: 'org', label: '组织架构', icon: 'building', path: '/app/org' },
  { id: 'process', label: '工作审批', icon: 'clipboard', path: '/app/process' },
  { id: 'im', label: '即时通讯', icon: 'message', path: '/app/im' },
  { id: 'calendar', label: '日历', icon: 'calendar', path: '/app/calendar' },
  { id: 'meeting', label: '会议', icon: 'users', path: '/app/meeting' },
  { id: 'file', label: '文件', icon: 'folder', path: '/app/file' },
  { id: 'bbs', label: '论坛', icon: 'chat', path: '/app/bbs' },
  { id: 'ai', label: 'AI助手', icon: 'sparkles', path: '/app/admin' },
]

// 今日日程：先取本人可见日历，再按日历拉事件；无日历/无事件均走真实空态，不展示硬编码安排。
interface DashboardScheduleItem {
  id: string
  time: string
  title: string
}
const scheduleItems = ref<DashboardScheduleItem[]>([])
const scheduleLoading = ref(false)
const scheduleLoaded = ref(false)

function eventTime(raw: unknown): string {
  const matched = String(raw ?? '').match(/(\d{2}:\d{2})/)
  return matched ? matched[1] : '--:--'
}

function eventMatchesToday(raw: unknown, todayKey: string): boolean {
  const text = String(raw ?? '')
  return text.startsWith(todayKey) || (text.includes('T') && text.slice(0, 10) === todayKey)
}

async function loadTodaySchedule(): Promise<void> {
  scheduleLoading.value = true
  try {
    const calendarsResp = (await api.get('/api/calendar/calendar/list/my')) as any
    const calendars: any[] = [
      ...(calendarsResp?.data?.my_calendars ?? []),
      ...(calendarsResp?.data?.unit_calendars ?? []),
      ...(calendarsResp?.data?.follow_calendars ?? []),
    ]
    if (calendars.length === 0) {
      scheduleItems.value = []
      scheduleLoaded.value = true
      return
    }
    const lists = await Promise.all(
      calendars
        .slice(0, 3)
        .map((cal) =>
          api.get(`/api/calendar/event/list/${encodeURIComponent(String(cal.id))}`).catch(() => ({ data: [] })),
        ),
    )
    const now = new Date()
    const todayKey =
      now.getFullYear() +
      '-' +
      String(now.getMonth() + 1).padStart(2, '0') +
      '-' +
      String(now.getDate()).padStart(2, '0')
    const events = lists.flatMap((resp: any) => (Array.isArray(resp?.data) ? resp.data : []))
    scheduleItems.value = events
      .filter((e: any) => {
        const raw = e.startTime ?? e.start ?? e.beginTime ?? e.time ?? ''
        return eventMatchesToday(raw, todayKey)
      })
      .map((e: any, i: number) => ({
        id: String(e.id ?? i),
        time: eventTime(e.startTime ?? e.start ?? e.beginTime ?? e.time),
        title: String(e.title ?? e.name ?? e.summary ?? '日程'),
      }))
      .sort((a: DashboardScheduleItem, b: DashboardScheduleItem) => a.time.localeCompare(b.time))
    scheduleLoaded.value = true
  } catch {
    scheduleItems.value = []
    scheduleLoaded.value = true
  } finally {
    scheduleLoading.value = false
  }
}

// 实时统计数据
// 失败时 data 仍是 undefined，`?? 0` 会把「取数失败」渲染成真实的 0；因此单独暴露
// countError，并把失败的计数显示为「—」而不是 0。
const {
  data: procCounts,
  isError: procFailed,
  error: procError,
} = useQuery({
  queryKey: ['dash', 'proc'],
  queryFn: () =>
    Promise.all([
      workbenchService.countStarted(),
      workbenchService.countCompleted(),
    ]),
})
const {
  data: msgCount,
  isError: msgFailed,
  error: msgError,
} = useQuery({
  queryKey: ['dash', 'msg'],
  queryFn: () => workbenchService.unreadCount(),
  staleTime: 15000,
  refetchInterval: 30000,
})
const countError = computed(() => {
  if (!procFailed.value && !msgFailed.value) return ''
  return describeListError('统计计数加载失败', procError.value ?? msgError.value)
})
const statCount = (idx: 0 | 1, failed: boolean, source: unknown): number | null => {
  if (failed) return null
  return ((source as any[] | undefined)?.[idx] as any)?.data?.count ?? 0
}

const qc = useQueryClient()
function reloadCounts(): void {
  void qc.invalidateQueries({ queryKey: ['dash', 'proc'] })
  void qc.invalidateQueries({ queryKey: ['dash', 'msg'] })
}

const stats = computed(() => [
  {
    icon: 'clipboard',
    label: '待审批',
    value: approvalCount.value,
    color: 'var(--color-warning)',
    trendText: '↑ 较昨日',
    trendDir: 'up',
  },
  {
    icon: 'message',
    label: '未读消息',
    value: msgFailed.value ? null : (((msgCount.value as any)?.data?.count ?? 0) as number),
    color: 'var(--color-primary)',
    trendText: '实时',
    trendDir: 'neutral',
  },
  {
    icon: 'check',
    label: '已办结',
    value: statCount(1, procFailed.value, procCounts.value),
    color: 'var(--color-success)',
    trendText: '本月累计',
    trendDir: 'neutral',
  },
  {
    icon: 'calendar',
    label: '今日日程',
    value: scheduleLoaded.value ? scheduleItems.value.length : null,
    color: 'var(--color-accent)',
    trendText: scheduleItems.value.length ? '今日安排' : '暂无安排',
    trendDir: 'neutral',
  },
])

// 统计卡分布条：按同源计数占比计算，全部为 0 时不画条，避免制造虚假的「满格」错觉。
const statDistribution = computed<Record<string, number>>(() => {
  const values = stats.value.map((s) => (typeof s.value === 'number' && s.value > 0 ? s.value : 0))
  // 分布条按「相对最大值」归一，表达同屏卡片间的量级对比；
  // 不使用各卡占比之和为 100% 的口径，避免单项非零就被误读为独占全部。
  const max = Math.max(...values)
  if (max === 0) return {}
  return Object.fromEntries(stats.value.map((s, i) => [s.label, Math.round((values[i] / max) * 100)]))
})

// 待办列表
const pendingLoading = ref(false)
const pendingError = ref('')
const pendingItems = ref<
  Array<{ id: string; title?: string; processName?: string; appName?: string; createTime?: string }>
>([])
const pendingLoaded = ref(false)
// 真实待办总数（取自分页响应 count），独立于预览列表 slice(0, 5)，避免统计卡被预览长度截断。
const pendingTotal = ref<number | null>(null)

// DR-02: 「待审批」统计卡与「我的待办」列表同源，避免同屏出现「统计 0 / 列表 5 条」矛盾。
// 首次加载完成前与取数失败时返回 null（模板渲染占位），成功后返回真实分页待办条数。
const approvalCount = computed<number | null>(() =>
  !pendingLoaded.value || pendingError.value ? null : pendingTotal.value,
)

async function loadPending(): Promise<void> {
  pendingLoading.value = true
  pendingError.value = ''
  try {
    // 待办与 ProcessWork「待我处理」同源：GET task/list/my/paging（200，回带 title/processName/createTime）。
    // 旧的 work/list/filter/manage 路由为 3 占位符坏桩（handler 仅 2 参），必 500，弃用。
    const resp = await workbenchService.listMyTodos(1, 20)
    const rows = ((resp as any)?.data ?? []) as Array<{ id: string; title?: string; processName?: string; appName?: string; createTime?: string }>
    // 统计卡取真实分页条数（与 H5 同口径），预览只截 5 条，二者分离。
    pendingTotal.value = (resp as any)?.count ?? rows.length
    pendingItems.value = rows.slice(0, 5)
    pendingLoaded.value = true
  } catch (e) {
    // 失败保留旧待办并显式报错，不能和「真的没有待办」混成同一种空态。
    pendingError.value = describeListError('待办加载失败', e)
  } finally {
    pendingLoading.value = false
  }
}

// 通知公告：取本人即时消息流，真正没有消息才显示空态。
const recentItems = ref<Array<{ icon: string; text: string; time: string }>>([])
const recentLoading = ref(false)
async function loadRecent(): Promise<void> {
  recentLoading.value = true
  try {
    const resp = (await workbenchService.listRecentMessages()) as any
    const rows: any[] = Array.isArray(resp?.data) ? resp.data : []
    recentItems.value = rows.slice(0, 5).map((message) => ({
      icon: 'message',
      text: String(message.content ?? message.text ?? '消息').slice(0, 80),
      time: fmtTime(String(message.createTime ?? '')),
    }))
  } catch {
    recentItems.value = []
  } finally {
    recentLoading.value = false
  }
}

function navigateTo(path: string): void {
  router.push(path)
}
function fmtTime(ts?: string): string {
  return ts ? formatServerDateTime(ts) : ''
}

onMounted(() => {
  void loadPending()
  void loadTodaySchedule()
  void loadRecent()
})

const api_data_doc_692_data = ref<any[]>([])
const api_document_46_data = ref<any[]>([])
const api_data_doc_868_data = ref<any[]>([])
const api_data_doc_344_data = ref<any[]>([])
const api_d_1_a_b_c_data = ref<any[]>([])
const api_data_doc_386_data = ref<any[]>([])
</script>

<style scoped>
.dashboard { display: flex; flex-direction: column; gap: var(--space-section-gap); padding: var(--space-6); }
.welcome-bar { display: flex; align-items: center; justify-content: space-between; padding: var(--space-5) var(--space-6); background: var(--ai-gradient-surface); border: 1px solid var(--ai-glass-border); border-radius: var(--ai-cmd-radius); backdrop-filter: var(--ai-glass-blur); transition: background var(--ai-motion-fast) var(--ai-ease-spring); }
.welcome-heading { display: flex; align-items: baseline; margin: 0; font-size: 20px; letter-spacing: -0.01em; }
.greeting { font-size: 14px; color: var(--ink-muted); }
.user-name { font-size: 20px; font-weight: 700; color: var(--ink); margin: 0 var(--space-2); }
.welcome-msg { font-size: 13px; color: var(--ink-secondary); }
.datetime { text-align: right; }
.time { font-size: 28px; font-weight: 700; color: var(--ink); font-variant-numeric: tabular-nums; }
.date { font-size: 12px; color: var(--ink-muted); margin-top: var(--space-1); }
.stat-placeholder { color: var(--ink-muted); font-size: 22px; }
.raw-key-subtext { color: var(--ink-muted); font-size: 11px; margin-right: var(--space-2); }
.empty-cta { display: inline-block; margin-top: var(--space-2); color: var(--brand); font-size: 12px; text-decoration: none; }
.empty-cta:hover { color: var(--brand-strong); }
.stats-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: var(--ai-grid-4); }
.stat-card { padding: var(--space-5); background: var(--surface); border: 1px solid var(--hairline); border-radius: var(--radius-lg); gap: var(--ai-grid-4); transition: border-color var(--transition-fast) var(--ease-out), transform var(--transition-fast) var(--ease-out); }
.stat-card:hover { border-color: var(--brand); transform: translateY(-2px); }
.stat-icon svg { width: 24px; height: 24px; fill: none; stroke: var(--brand); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.stat-value { font-size: 28px; font-weight: 700; color: var(--ink); font-variant-numeric: tabular-nums; }
.stat-label { font-size: 12px; color: var(--ink-muted); margin-top: var(--space-1); }
.stat-trend { font-size: 11px; margin-top: var(--space-2); }
.stat-trend.up { color: var(--success); }
.stat-distribution { height: 4px; margin-top: var(--space-2); border-radius: var(--radius-sm); background: var(--surface-2); overflow: hidden; }
.stat-bar { display: block; height: 100%; border-radius: inherit; background: var(--bar-color, var(--brand)); }
.quick-access-section { padding: var(--space-5); background: var(--surface); border: 1px solid var(--hairline); border-radius: var(--radius-lg); }
.panel-header { display: flex; align-items: center; justify-content: space-between; margin-bottom: var(--space-3); }
.panel-header h2 { font-size: 14px; font-weight: 600; color: var(--ink); margin: 0; }
.quick-hint { font-size: 12px; color: var(--ink-muted); }
.quick-access { display: grid; grid-template-columns: repeat(auto-fill, minmax(120px, 1fr)); gap: var(--space-3); }
.quick-card { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: var(--space-2); min-height: 88px; padding: var(--space-3); text-decoration: none; background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-md); transition: border-color var(--transition-fast) var(--ease-out), transform var(--transition-fast) var(--ease-out); }
.quick-card:hover { border-color: var(--brand); transform: translateY(-2px); }
.quick-icon svg { width: 24px; height: 24px; fill: none; stroke: var(--brand); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
.quick-label { font-size: 12px; color: var(--ink-secondary); }
.main-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(320px, 1fr)); gap: var(--space-4); }
.todo-section, .schedule-section, .notice-section { padding: var(--space-5); background: var(--surface); border: 1px solid var(--hairline); border-radius: var(--radius-lg); }
.panel-more { font-size: 12px; color: var(--brand); text-decoration: none; cursor: pointer; border: 0; background: transparent; padding: var(--space-1) var(--space-2); }
.panel-more:hover { color: var(--brand-strong); }
.notice-actions { display: flex; align-items: center; gap: var(--space-2); }
.section-subtitle { font-size: 12px; color: var(--ink-muted); margin: 0 0 var(--space-2); }
.schedule-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: var(--space-3); }
.schedule-slots { display: contents; }
.schedule-slot { display: flex; align-items: center; gap: var(--space-2); padding: var(--space-3); background: var(--surface-2); border-radius: var(--radius-md); border-left: 2px solid var(--brand); }
.slot-time { font-size: 13px; font-weight: 600; color: var(--brand); font-variant-numeric: tabular-nums; }
.slot-desc { font-size: 12px; color: var(--ink-secondary); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.pending-item { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3); background: var(--surface-2); border-radius: var(--radius-md); margin-bottom: var(--space-2); border: 1px solid transparent; }
.pending-item:hover { border-color: var(--brand); }
.pending-icon svg { width: 18px; height: 18px; fill: none; stroke: var(--brand); stroke-width: 1.8; }
.pending-info { flex: 1; min-width: 0; }
.pending-title { font-size: 13px; color: var(--ink); font-weight: 500; }
.pending-meta { font-size: 11px; color: var(--ink-muted); margin-top: var(--space-1); }
.handle-btn { padding: var(--space-1) var(--space-3); border-radius: var(--radius-sm); border: 1px solid var(--brand); background: var(--surface); color: var(--brand); cursor: pointer; font-size: 12px; }
.handle-btn:hover { background: var(--brand); color: #fff; }
.recent-list { display: flex; flex-direction: column; gap: var(--space-2); }
.recent-item { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-3); background: var(--surface-2); border-radius: var(--radius-md); }
.recent-icon svg { width: 16px; height: 16px; fill: none; stroke: var(--brand); stroke-width: 1.8; }
.recent-text { flex: 1; font-size: 13px; color: var(--ink-secondary); }
.recent-time { font-size: 11px; color: var(--ink-muted); white-space: nowrap; }
.loading-state, .error-banner { padding: var(--space-3); border-radius: var(--radius-md); background: var(--surface-2); color: var(--ink-muted); }
.error-banner { background: var(--surface-2); color: var(--ink); display: flex; justify-content: space-between; align-items: center; }
.retry-btn { border: 1px solid var(--brand); background: var(--surface); color: var(--brand); border-radius: var(--radius-sm); padding: var(--space-1) var(--space-3); cursor: pointer; }
.skeleton-row { height: 40px; background: var(--surface-2); border-radius: var(--radius-sm); margin-bottom: var(--space-2); animation: dash-pulse 1.4s ease-in-out infinite; }
@keyframes dash-pulse { 0%, 100% { opacity: 0.5; } 50% { opacity: 1; } }
.empty-state { color: var(--ink-muted); font-size: 13px; text-align: center; padding: var(--space-5); }
@media (prefers-reduced-motion: reduce) { .skeleton-row { animation: none; } .stat-card, .quick-card { transition: none; } }
</style>
