<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="calendar-view page-shell" data-testid="calendar-business-view">
    <div class="cal-header view-header o2-card" data-testid="calendar-header">
      <div>
        <h1>工作日历</h1>
        <p class="subtitle">查看日程安排、管理日程事件</p>
      </div>
      <div class="header-controls" role="group" aria-label="月份导航">
        <button class="nav-btn" aria-label="上一月" @click="prevMonth">‹</button>
        <span class="month-label">{{ currentYear }}年{{ currentMonth }}月</span>
        <button class="nav-btn" aria-label="下一月" @click="nextMonth">›</button>
        <button class="today-btn" @click="goToday">回到今天</button>
      </div>
    </div>

    <div class="cal-scope o2-card" role="tablist" aria-label="日历范围" data-testid="calendar-scope-tabs">
      <button
        class="cll-tab"
        role="tab"
        :aria-selected="calScope==='my'"
        :class="{on:calScope==='my'}" :aria-pressed="calScope==='my'"
        @click="loadCalendars('my')"
      >我的日历（{{ myCals.length }}）</button>
      <button
        class="cll-tab"
        role="tab"
        :aria-selected="calScope==='public'"
        :class="{on:calScope==='public'}" :aria-pressed="calScope==='public'"
        @click="loadCalendars('public')"
      >公共日历（{{ pubCals.length }}）</button>
      <div v-if="calListError" class="cll-error">{{ calListError }}</div>
      <div v-if="(calScope==='my'?myCals:pubCals).length" class="cal-chip-row">
        <button
          v-for="c in (calScope==='my'?myCals:pubCals)"
          :key="c.id"
          class="cal-chip"
          :class="{on: activeCal?.id === c.id}"
          :style="{borderColor:c.color||'var(--brand)'}"
          @click="selectCalendar(c)"
          :aria-label="c.name || '选择日历'"
        >{{ c.name || '未命名日历' }}</button>
      </div>
      <div class="cal-create-wrap">
        <button
          type="button"
          class="cal-create-entry today-btn"
          data-testid="calendar-create-entry"
          :aria-expanded="calCreateOpen"
          aria-label="新建日历"
          @click="calCreateOpen = !calCreateOpen"
        >+ 新建日历</button>
        <form
          v-if="calCreateOpen"
          class="cal-create-form o2-card"
          data-testid="calendar-create-form"
          @submit.prevent="calWriteCE('calCreate')"
        >
          <label class="cal-create-label">
            <span>日历名称</span>
            <input v-model="calCreateForm.name" class="cal-create-input" placeholder="请输入日历名称" aria-label="日历名称" required />
          </label>
          <label class="cal-create-label">
            <span>颜色（可选）</span>
            <input v-model="calCreateForm.color" class="cal-create-color" type="color" aria-label="日历颜色" />
          </label>
          <button type="submit" class="today-btn" :disabled="creatingCal">{{ creatingCal ? '创建中…' : '创建日历' }}</button>
          <button type="button" class="cal-create-cancel" @click="calCreateOpen = false">取消</button>
        </form>
      </div>
    </div>

    <div v-if="eventsLoadError" class="list-error-banner" role="alert" aria-live="assertive">
      <span class="list-error-text">{{ eventsLoadError }}</span>
      <button class="list-error-retry" @click="retryLoadEvents">重试</button>
    </div>
    <div class="calendar-grid o2-card" data-testid="calendar-month-grid">
      <div class="weekday-row">
        <div v-for="d in weekdays" :key="d" class="weekday">{{ d }}</div>
      </div>
      <div class="days-grid">
        <div
          v-for="cell in calendarCells"
          :key="cell.key"
          class="day-cell"
          :class="{
            otherMonth: cell.month !== currentMonth,
            today: cell.isToday,
            hasEvent: cell.events?.length > 0
          }"
          @click="selectDay(cell)"
        >
          <div class="day-num">{{ cell.day }}</div>
          <div v-if="cell.events?.length" class="day-events">
            <div
              v-for="evt in cell.events?.slice(0, 2)"
              :key="evt.id"
              class="day-event-dot"
              :style="{ background: evt.color || 'var(--brand)' }"
              :title="evt.title"
            ></div>
            <span v-if="cell.events.length > 2" class="more-events">+{{ cell.events.length - 2 }}</span>
          </div>
        </div>
      </div>
    </div>

    <div v-if="selectedDate" class="cal-events event-panel o2-card" data-testid="calendar-day-events">
      <div class="panel-header">
        <h2>{{ selectedDate.year }}年{{ selectedDate.month }}月{{ selectedDate.day }}日 · 当日日程</h2>
        <button class="close-btn" aria-label="关闭当日日程" @click="selectedDate = null">✕</button>
      </div>
      <div v-if="dayEvents.length === 0" class="empty-events"><p>当天暂无日程安排</p></div>
      <div v-else class="event-list">
        <div v-for="evt in dayEvents" :key="evt.id" class="event-card">
          <div class="event-color" :style="{ background: evt.color || 'var(--brand)' }"></div>
          <div class="event-info">
            <div class="event-title">{{ evt.title }}</div>
            <div class="event-time">{{ formatBusinessDateTime(evt.startTime) }} - {{ formatBusinessDateTime(evt.endTime) }}</div>
          </div>
        </div>
      </div>
    </div>

    <div v-if="activeCal" class="cal-compose event-mgr o2-card" data-testid="calendar-event-manager">
      <div class="panel-header">
        <h2>{{ activeCal.name }} · 日程管理</h2>
        <button class="close-btn" aria-label="关闭日程管理" @click="closeCalendar">✕</button>
      </div>
      <div class="evt-form cal-manage-actions">
        <button type="button" class="today-btn" data-testid="calendar-rename-entry" @click="toggleRenameForm">改名</button>
        <button type="button" class="cal-create-cancel" data-testid="calendar-remove-entry" :disabled="removingCal" @click="removeActiveCalendar">删除日历</button>
      </div>
      <form v-if="calRenameOpen" class="evt-form" data-testid="calendar-rename-form" @submit.prevent="renameActiveCalendar">
        <input v-model="calRenameForm.name" class="evt-input" aria-label="日历名称" placeholder="请输入日历名称" />
        <button type="submit" class="today-btn" :disabled="renamingCal">{{ renamingCal ? '保存中…' : '保存名称' }}</button>
        <button type="button" class="cal-create-cancel" @click="cancelRenameForm">取消</button>
      </form>
      <div v-if="activeCalDetail" class="cal-meta">类型：{{ activeCalDetail.calendarType || activeCalDetail.type || '—' }} · 负责人：{{ activeCalDetail.createor || '—' }}</div>
      <div v-if="calMeta" class="cal-meta">{{ calMeta }}</div>

      <form class="evt-form" @submit.prevent="createEvent" data-testid="calendar-event-form">
        <input v-model="evtForm.title" class="evt-input" placeholder="日程标题" aria-label="日程标题" required />
        <input v-model="evtForm.startTime" class="evt-input" type="datetime-local" aria-label="开始时间" required />
        <input v-model="evtForm.endTime" class="evt-input" type="datetime-local" aria-label="结束时间" required />
        <input v-model="evtForm.location" class="evt-input" placeholder="地点（可选）" aria-label="地点" />
        <button type="submit" class="today-btn" :disabled="creatingEvent">新建日程</button>
      </form>

      <ListLoadError v-if="calEvents.length > 0 && calEventsError" mode="banner" :message="calEventsError" @retry="loadCalEvents" />
      <ListLoadError v-if="calEvents.length === 0 && calEventsError" mode="empty" :message="calEventsError" @retry="loadCalEvents" />
      <div v-else-if="calEvents.length === 0" class="empty-events"><p>该日历暂无日程</p></div>
      <div v-else class="event-list">
        <div v-for="evt in calEvents" :key="evt.id" class="event-card">
          <div class="event-color" :style="{ background: 'var(--brand)' }"></div>
          <div class="event-info">
            <div class="event-title">{{ evt.title }}</div>
            <div class="event-time">{{ formatBusinessDateTime(evt.startTime) }} - {{ formatBusinessDateTime(evt.endTime) }}<span v-if="evt.location"> · 📍{{ evt.location }}</span></div>
          </div>
          <button class="evt-del" title="结束日程" :disabled="finishingEvent" @click="finishEvent(evt)">✓ 结束</button>
          <button class="evt-del" title="删除日程" :disabled="removingEvent" @click="removeEvent(evt)">✕</button>
        </div>
      </div>
    </div>
    <div class="cal-messages o2-card" data-testid="calendar-message-section">
      <div class="panel-header">
        <h2>日历留言</h2>
        <span v-if="activeCal" class="cll-note">留言到：{{ activeCal.name || '未命名日历' }}</span>
        <span v-else class="cll-note">先在上方选择一个日历</span>
      </div>
      <AsyncState
        v-if="messagesLoading || messagesError"
        :loading="messagesLoading"
        :error="messagesError"
        @retry="loadMessages"
      />
      <EmptyState v-else-if="calMessages.length === 0" title="暂无留言。选中日历后可以写下第一条留言。" />
      <div v-else class="event-list">
        <div v-for="m in calMessages" :key="m.id" class="event-card" data-testid="calendar-message-item">
          <div class="event-info">
            <div class="event-title">{{ m.title || '未命名留言' }}</div>
            <div class="event-body">{{ m.body || '（无正文）' }}</div>
            <div class="event-time">{{ m.createTime ? formatBusinessDateTime(m.createTime) : '时间未知' }} · {{ calendarName(m.calendarId) }}</div>
          </div>
        </div>
      </div>
      <form class="evt-form msg-form" data-testid="calendar-message-form" @submit.prevent="createMessage">
        <input v-model="msgForm.title" class="evt-input" placeholder="留言标题" aria-label="留言标题" required />
        <input v-model="msgForm.body" class="evt-input" placeholder="留言内容" aria-label="留言内容" />
        <button type="submit" class="today-btn" :disabled="!activeCal || sendingMessage">{{ sendingMessage ? '发送中…' : '发布留言' }}</button>
      </form>
      <div v-if="messageWriteError" class="cll-error" role="alert">{{ messageWriteError }}</div>
    </div>
    <LocalPromptHost />
  </div>
</template>

<script setup lang="ts">
import { LocalPromptHost } from '../utils/localPrompt'
import { calendarService } from '../../../../packages/apis/src/domainFacades'
import { computed, ref } from 'vue'
import { calendarBusinessToday, calendarCellKey, shiftCalendarMonth } from '../utils/calendarGrid'
import { formatBusinessDateTime } from '../utils/date'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { AsyncState, EmptyState } from '@oa4rust/ui'
import { describeListError } from './listQuery'

interface CalendarEvent {
  id: string
  title: string
  startTime: string
  endTime: string
  color?: string
  calendarId?: string
}

const initialToday = calendarBusinessToday()
const currentYear = ref(initialToday.year)
const currentMonth = ref(initialToday.month)
const selectedDate = ref<{ year: number; month: number; day: number } | null>(null)

interface CalItem {
  id: string
  name?: string
  color?: string
  isPublic?: boolean
}
const calScope = ref<'my' | 'public'>('my')
const myCals = ref<CalItem[]>([])
const pubCals = ref<CalItem[]>([])
// R311：新建日历入口表单状态（替代 prompt，可见可访问）
const calCreateOpen = ref(false)
const creatingCal = ref(false)
const calCreateForm = ref({ name: '', color: '#1462be' })
// 选中日历的改名/删除：只操作 activeCal，端点 /calendar/calendar/update 与 /calendar/calendar/remove
const calRenameOpen = ref(false)
const calRenameForm = ref({ id: '', name: '' })
// issue-583：每次选择/关闭日历递增，异步响应只在序号与当前选中 ID 都匹配时落盘。
let selectSeq = 0
const renamingCal = ref(false)
const removingCal = ref(false)

// 日历新建：走 /calendar/calendar/create（与「我的日历」列表同轨，避免另一套表在 legacy 列表不可见）。改名/删除日历见 renameActiveCalendar / removeActiveCalendar。
async function calWriteCE(op: string) {
  try {
    if (op === 'calCreate') {
      const name = calCreateForm.value.name.trim()
      if (!name) {
        toast.error('请输入日历名称')
        return
      }
      if (creatingCal.value) return
      creatingCal.value = true
      try {
        // POST calendar/create —— 与「我的日历」列表同轨，避免 core/entity 创建在 legacy 列表不可见
        const r: any = await calendarService.createCalendar({
          name,
          type: 'person',
          color: calCreateForm.value.color || '#1462be',
        })
        const created: any = (r?.data?.data ?? r?.data ?? {}) as any
        const newId = created?.id != null ? String(created.id) : ''
        calCreateForm.value = { name: '', color: '#1462be' }
        calCreateOpen.value = false
        toast.success('日历已创建')
        await loadCalendars('my')
        if (newId) {
          const fresh = myCals.value.find((c) => String(c.id) === newId)
          await selectCalendar(fresh ?? { id: newId, name: created?.name || name, color: created?.color || '#1462be' })
        }
        return
      } finally {
        creatingCal.value = false
      }
    }
  } catch (err: any) {
    toast.error(`日历操作失败: ${err?.message ?? ''}`)
  }
}
function cancelRenameForm(): void {
  calRenameOpen.value = false
  calRenameForm.value = { id: '', name: '' }
}
function toggleRenameForm(): void {
  if (calRenameOpen.value) {
    cancelRenameForm()
    return
  }
  const cal = activeCal.value
  if (!cal) return
  // issue-584：草稿与打开时的日历 ID 绑定，切换/关闭日历后旧草稿不可提交到新日历。
  calRenameForm.value = { id: String(cal.id), name: cal.name ?? '' }
  calRenameOpen.value = true
}

async function renameActiveCalendar(): Promise<void> {
  const cal = activeCal.value
  if (!cal || renamingCal.value) return
  const targetId = String(cal.id)
  if (calRenameForm.value.id && calRenameForm.value.id !== targetId) {
    calRenameOpen.value = false
    toast.error('所选日历已变更，请重新打开改名')
    return
  }
  const name = calRenameForm.value.name.trim()
  if (!name) {
    toast.error('请输入日历名称')
    return
  }
  renamingCal.value = true
  try {
    await calendarService.updateCalendar(targetId, name)
    toast.success('日历已改名')
    await loadCalendars('my')
    // 保存期间已切换/关闭：旧完成回调不得重新选中旧日历或覆盖新选择。
    if (String(activeCal.value?.id ?? '') === targetId) {
      activeCal.value = { ...cal, name }
      calRenameOpen.value = false
      calRenameForm.value = { id: '', name: '' }
    }
  } catch (err: any) {
    toast.error(`日历改名失败: ${err?.message ?? ''}`)
  } finally {
    renamingCal.value = false
  }
}

async function removeActiveCalendar(): Promise<void> {
  const cal = activeCal.value
  if (!cal || removingCal.value) return
  const id = String(cal.id)
  if (!(await confirmMsg('确定删除该日历？删除后不再出现在「我的日历」中。'))) return
  removingCal.value = true
  try {
    await calendarService.removeCalendar(id)
    toast.success('日历已删除')
    // issue-589：删除当前日历与关闭同口径清空事件/详情/辅助信息/改名草稿，并让在途旧请求失效。
    if (String(activeCal.value?.id ?? '') === id) {
      activeCal.value = null
      calRenameOpen.value = false
      if (typeof closeCalendar === 'function') closeCalendar()
    }
    await loadCalendars('my')
  } catch (err: any) {
    toast.error(`删除日历失败: ${err?.message ?? ''}`)
  } finally {
    removingCal.value = false
  }
}

async function loadCalendars(scope: 'my' | 'public') {
  calScope.value = scope
  calListError.value = ''
  try {
    // GET calendar/calendar/list/my | list/public —— 我的/公共日历列表（字面量路径，避免提取器归一化为 list/{}）
    const r: any =
      scope === 'my'
        ? await calendarService.listMyCalendars()
        : await calendarService.listPublicCalendars()
    // 后端信封：my 返回 {data:{my_calendars:[],unit_calendars:[],follow_calendars:[]}}，public 返回 {data:[]}
    const raw = (r?.data?.data ?? r?.data ?? []) as any
    // issue-582：分组响应合并个人日历与单位日历（以及兼容的 list），按 id 去重；旧数组形状保持原样。
    let list: CalItem[] = []
    if (Array.isArray(raw)) {
      list = raw as CalItem[]
    } else if (raw && typeof raw === 'object') {
      const grouped = [
        ...(Array.isArray(raw.my_calendars) ? raw.my_calendars : []),
        ...(Array.isArray(raw.unit_calendars) ? raw.unit_calendars : []),
        ...(Array.isArray(raw.list) ? raw.list : []),
      ] as CalItem[]
      const seen = new Set<string>()
      list = grouped.filter((c) => {
        const id = String(c?.id ?? '')
        if (!id || seen.has(id)) return false
        seen.add(id)
        return true
      })
    }
    if (scope === 'my') myCals.value = list
    else pubCals.value = list
  } catch (e) {
    // 失败保留旧日历并显式报错，按钮上的计数不能把失败显示成 0。
    calListError.value = describeListError('日历列表加载失败', e)
  }
}

// ── 选中日历 → 事件管理（消费 core calendar 事件族真实路由）──────────
interface CalDetail {
  id: string
  name?: string
  calendarType?: string
  type?: string
  createor?: string
}
const activeCal = ref<CalItem | null>(null)
const activeCalId = computed(() => String(activeCal.value?.id ?? ''))
const activeCalDetail = ref<CalDetail | null>(null)
const calMeta = ref('')
const calEvents = ref<CalendarEvent[]>([])
const calEventsError = ref('')
const calListError = ref('')
const evtForm = ref({ title: '', startTime: '', endTime: '', location: '' })

// 初始加载必须晚于 calListError 等 ref 声明：loadCalendars 首行写 calListError.value，
// 提前调用会触发暂时性死区（浏览器报 Cannot access 'calListError' before initialization）。
loadCalendars('my')

// ── 日历留言：读取本人留言 + 选中日历后发布 ───────────────────────
interface CalMessage {
  id: string
  calendarId?: string
  title?: string
  body?: string
  createTime?: string
}
const calMessages = ref<CalMessage[]>([])
const messagesError = ref('')
const messagesLoading = ref(false)
const sendingMessage = ref(false)
const messageWriteError = ref('')
const msgForm = ref({ title: '', body: '' })

function calendarName(id?: string): string {
  if (!id) return '未指定日历'
  const hit = [...myCals.value, ...pubCals.value].find((c) => String(c.id) === String(id))
  return hit?.name || '其他日历'
}

async function loadMessages(): Promise<void> {
  messagesLoading.value = true
  messagesError.value = ''
  try {
    // GET /calendar_assemble_control/message/list —— 后端只返回当前登录人自己的留言。
    const r: any = await calendarService.listMessages()
    const raw = (r?.data?.data ?? r?.data ?? []) as any
    calMessages.value = (Array.isArray(raw) ? raw : Array.isArray(raw?.list) ? raw.list : []) as CalMessage[]
  } catch (e) {
    // 失败保留旧留言并显式报错，不能和「确实没有留言」混成同一种空态。
    messagesError.value = describeListError('日历留言加载失败', e)
  } finally {
    messagesLoading.value = false
  }
}

async function createMessage(): Promise<void> {
  if (sendingMessage.value) return
  if (!activeCal.value) {
    toast.error('请先选择一个日历')
    return
  }
  const title = msgForm.value.title.trim()
  if (!title) {
    toast.error('请输入留言标题')
    return
  }
  sendingMessage.value = true
  messageWriteError.value = ''
  try {
    // POST /calendar_assemble_control/message —— 后端按 calendarId/title/body 取值，留言人取会话身份。
    await calendarService.createMessage({ calendarId: String(activeCal.value.id), title, body: msgForm.value.body.trim() })
    msgForm.value = { title: '', body: '' }
    toast.success('留言已发布')
    await loadMessages()
  } catch (e: any) {
    // 后端信封原文直接展示，不自行改写为成功。
    messageWriteError.value = '留言发布失败：' + (e?.message ?? '')
  } finally {
    sendingMessage.value = false
  }
}

loadMessages()

async function selectCalendar(c: CalItem): Promise<void> {
  const seq = ++selectSeq
  const id = String(c.id)
  activeCal.value = c
  activeCalDetail.value = null
  calMeta.value = ''
  cancelRenameForm()
  // 切日历先清旧事件：否则新日历加载失败时会把上一个日历的事件当成当前日历的数据展示。
  calEvents.value = []
  calEventsError.value = ''
  const stale = () => seq !== selectSeq || activeCalId.value !== id
  try {
    // GET calendar/{id} —— 与创建/列表同轨（legacy Pool 轨），跨 core 轨会 404
    const d: any = await calendarService.getCalendar(id)
    if (stale()) return
    activeCalDetail.value = (d?.data ?? null) as CalDetail | null
  } catch {
    if (stale()) return
    activeCalDetail.value = null
  }
  if (stale()) return
  await Promise.all([loadCalEvents(seq, id), loadCalMeta(id, seq)])
}

// 消费 assemble_control 关注/管理员族真实路由（打开日历时展示关注状态、管理员身份、管理员名单）
async function loadCalMeta(id: string, seq = selectSeq): Promise<void> {
  calMeta.value = ''
  // issue-590：逐项保留成功/失败；失败项显示暂不可用，不能把超时当成「未关注/非管理员/0 人」。
  const [follow, mgr, mgrList] = await Promise.allSettled([
    calendarService.getFollow(id),
    calendarService.getManagerStatus(id),
    calendarService.listManagers(id),
  ])
  if (seq !== selectSeq || activeCalId.value !== String(id)) return
  const followText =
    follow.status === 'fulfilled' ? ((follow.value as any)?.data?.value === true ? '已关注' : '未关注') : '暂不可用'
  const mgrText =
    mgr.status === 'fulfilled' ? ((mgr.value as any)?.data?.value === true ? '你是管理员' : '非管理员') : '暂不可用'
  const listText =
    mgrList.status === 'fulfilled'
      ? `管理员 ${Array.isArray((mgrList.value as any)?.data) ? (mgrList.value as any).data.length : 0} 人`
      : '管理员人数暂不可用'
  calMeta.value = `关注：${followText} · ${mgrText} · ${listText}`
}

function closeCalendar(): void {
  selectSeq++
  activeCal.value = null
  activeCalDetail.value = null
  calMeta.value = ''
  calEventsError.value = ''
  calEvents.value = []
  cancelRenameForm()
}

/** legacy /calendar/event/list 的行是 snake_case（后端 CalendarEvent 无 serde rename）：归一时间键名；id/title/location 与未知键原样保留。 */
function normalizeCalendarEvent(row: any): CalendarEvent {
  return {
    ...row,
    startTime: String(row.startTime ?? row.start_time ?? ''),
    endTime: String(row.endTime ?? row.end_time ?? ''),
  }
}

// issue-586：后端 event/list 按 start_time/end_time 闭区间过滤，单页上限 CALENDAR_EVENT_PAGE_MAX=100。
// issue-587：前端按 UTC+8 业务日归属事件，而后端按原始 start_time 字符串过滤；
// 前后各留 1 天缓冲区，避免带 Z 时区的跨午夜事件（如 2026-11-30T17:00:00Z → 12月1日）被漏查，
// 真正展示仍由 calendarCells/dayEvents 按 businessDateKey 严格限定在可视月内。
const EVENT_PAGE_SIZE = 100
function monthRange(year: number, month: number): { startTime: string; endTime: string } {
  const prevLast = new Date(year, month - 1, 0)
  const nextFirst = new Date(year, month, 1)
  const ymd = (d: Date) =>
    `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
  return { startTime: `${ymd(prevLast)}T00:00`, endTime: `${ymd(nextFirst)}T23:59:59` }
}

async function loadCalEvents(seq = selectSeq, id = activeCalId.value): Promise<void> {
  if (!id) return
  const range = monthRange(currentYear.value, currentMonth.value)
  const stale = () =>
    seq !== selectSeq || activeCalId.value !== id || range.startTime !== monthRange(currentYear.value, currentMonth.value).startTime
  calEventsError.value = ''
  const collected: CalendarEvent[] = []
  try {
    for (let page = 1; page <= 100; page++) {
      // GET event/list/{calendarId} —— 与创建/列表同轨（legacy Pool 轨）
      const r: any = await calendarService.listEvents(String(id), {
        startTime: range.startTime,
        endTime: range.endTime,
        page,
        size: EVENT_PAGE_SIZE,
      })
      if (stale()) return
      const rows: any[] = Array.isArray(r?.data) ? r.data : []
      collected.push(...rows.map((row) => normalizeCalendarEvent(row ?? {})))
      calEvents.value = collected
      if (rows.length < EVENT_PAGE_SIZE) break
    }
  } catch (e: any) {
    if (stale()) return
    // 失败保留已加载页并显式报错，不能和「该日历确实没有事件」混成同一种空态。
    calEventsError.value = e?.message ?? '日历事件加载失败'
  }
}

// 在途守卫（t529）：无它则连点重复创建日程。按钮同时禁用。
const creatingEvent = ref(false)
async function createEvent(): Promise<void> {
  if (!activeCal.value || creatingEvent.value) return
  const f = evtForm.value
  // t991：校验必须在置 busy 之前。此前先 `creatingEvent = true` 再校验，缺字段
  // return 时 try/finally 还没开始 → 按钮永久禁用，本次会话内再也建不了日程。
  if (!f.title || !f.startTime || !f.endTime) {
    toast.error('标题与起止时间必填')
    return
  }
  // issue-588：datetime-local 两端同格式，按统一时刻比较（结束不得早于开始，等时允许）。
  const parseLocal = (v: string): number => {
    const m = /^(\d{4})-(\d{2})-(\d{2})[T ](\d{2}):(\d{2})(?::(\d{2}))?$/.exec(v.trim())
    if (!m) return Number.NaN
    const dt = new Date(Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]), Number(m[4]), Number(m[5]), Number(m[6] ?? '0')))
    if (dt.getUTCFullYear() !== Number(m[1]) || dt.getUTCMonth() !== Number(m[2]) - 1 || dt.getUTCDate() !== Number(m[3])) return Number.NaN
    return dt.getTime()
  }
  const startMs = parseLocal(f.startTime)
  const endMs = parseLocal(f.endTime)
  if (!Number.isFinite(startMs) || !Number.isFinite(endMs)) {
    toast.error('时间格式不正确')
    return
  }
  if (endMs < startMs) {
    toast.error('结束时间不能早于开始时间')
    return
  }
  creatingEvent.value = true
  try {
    // POST event/create —— 与日历创建/列表同轨（legacy Pool 轨）
    await calendarService.createEvent({
      calendarId: activeCal.value.id,
      title: f.title,
      startTime: f.startTime,
      endTime: f.endTime,
      location: f.location || undefined,
    })
    toast.success('事件已创建')
    evtForm.value = { title: '', startTime: '', endTime: '', location: '' }
    await loadCalEvents()
  } catch (e: any) {
    toast.error(`创建事件失败: ${e?.message ?? ''}`)
  } finally {
    creatingEvent.value = false
  }
}

const finishingEvent = ref(false)
const removingEvent = ref(false)

async function finishEvent(evt: CalendarEvent): Promise<void> {
  if (finishingEvent.value) return
  finishingEvent.value = true
  try {
    if (!(await confirmMsg('确定结束该事件？结束后不可恢复。'))) return
    // POST event/update —— 更新事件（置为结束状态）
    await calendarService.updateEvent(String(evt.id), 'CLOSED')
    toast.success('事件已结束')
    await loadCalEvents()
  } catch (e: any) {
    toast.error(`更新事件失败: ${e?.message ?? ''}`)
  } finally {
    finishingEvent.value = false
  }
}

async function removeEvent(evt: CalendarEvent): Promise<void> {
  if (removingEvent.value) return
  removingEvent.value = true
  try {
    if (!(await confirmMsg('确定删除该事件？'))) return
    // POST event/remove —— 删除事件
    await calendarService.removeEvent(String(evt.id))
    toast.success('事件已删除')
    await loadCalEvents()
  } catch (e: any) {
    toast.error(`删除事件失败: ${e?.message ?? ''}`)
  } finally {
    removingEvent.value = false
  }
}

const weekdays = ['日', '一', '二', '三', '四', '五', '六']

// t982：当月事件失败不能只剩空日历——显式报错并给出重试，避免被误读成「本月无日程」。
const eventsLoadError = computed(() => (calEventsError.value ? `日程加载失败：${calEventsError.value}` : ''))
function retryLoadEvents(): void {
  void loadCalEvents()
}
const allEvents = computed(() => calEvents.value)

// 生成日历网格
/** issue-587：与 formatBusinessDateTime 同口径的业务日期键；无时区墙钟原样，带时区先换算 UTC+8。 */
function businessDateKey(value: unknown): string {
  const s = String(value ?? '').trim()
  if (!s) return ''
  const m = /^(\d{4})-(\d{1,2})-(\d{1,2})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2}))?)?$/.exec(s)
  if (m) return `${m[1]}-${m[2].padStart(2, '0')}-${m[3].padStart(2, '0')}`
  const d = new Date(s)
  if (Number.isNaN(d.getTime())) return ''
  const shifted = new Date(d.getTime() + 8 * 60 * 60 * 1000)
  return `${shifted.getUTCFullYear()}-${String(shifted.getUTCMonth() + 1).padStart(2, '0')}-${String(shifted.getUTCDate()).padStart(2, '0')}`
}

const calendarCells = computed(() => {
  const year = currentYear.value
  const month = currentMonth.value
  const firstDay = new Date(year, month - 1, 1)
  const lastDay = new Date(year, month, 0)
  const startDayOfWeek = firstDay.getDay()
  const daysInMonth = lastDay.getDate()

  const cells: Array<{
    key: string
    day: number
    month: number
    year: number
    isToday: boolean
    events?: CalendarEvent[]
  }> = []

  // 上个月的尾部（跨年用真实年月，键补零）
  const prev = shiftCalendarMonth(year, month, -1)
  const prevMonthLastDay = new Date(prev.year, prev.month, 0).getDate()
  for (let i = startDayOfWeek - 1; i >= 0; i--) {
    const d = prevMonthLastDay - i
    cells.push({
      key: calendarCellKey(prev.year, prev.month, d),
      day: d,
      month: prev.month,
      year: prev.year,
      isToday: false,
    })
  }

  const businessToday = calendarBusinessToday()

  // 本月
  for (let d = 1; d <= daysInMonth; d++) {
    const dateStr = `${year}-${String(month).padStart(2, '0')}-${String(d).padStart(2, '0')}`
    // issue-587：月格与时间标签共用 UTC+8 业务日期键，带时区时间先换算，无时区墙钟保持原值。
    const dayEvents = allEvents.value.filter((e: CalendarEvent) => businessDateKey(e.startTime) === dateStr)
    cells.push({
      key: calendarCellKey(year, month, d),
      day: d,
      month,
      year,
      isToday: d === businessToday.day && month === businessToday.month && year === businessToday.year,
      events: dayEvents,
    })
  }

  // 下个月的头部（跨年用真实年月，键补零）
  const next = shiftCalendarMonth(year, month, 1)
  const remaining = (7 - (cells.length % 7)) % 7
  for (let d = 1; d <= remaining; d++) {
    cells.push({
      key: calendarCellKey(next.year, next.month, d),
      day: d,
      month: next.month,
      year: next.year,
      isToday: false,
    })
  }

  return cells
})

const dayEvents = computed(() => {
  if (!selectedDate.value) return []
  const { year, month, day } = selectedDate.value
  const dateStr = `${year}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`
  return allEvents.value.filter((e: CalendarEvent) => businessDateKey(e.startTime) === dateStr)
})

// issue-586：切换可视月后必须按新月份区间重新拉取日程，不能沿用上一个月缓存。
function reloadMonthEvents(): void {
  calEvents.value = []
  calEventsError.value = ''
  void loadCalEvents()
}

function prevMonth(): void {
  if (currentMonth.value === 1) {
    currentMonth.value = 12
    currentYear.value--
  } else {
    currentMonth.value--
  }
  reloadMonthEvents()
}

function nextMonth(): void {
  if (currentMonth.value === 12) {
    currentMonth.value = 1
    currentYear.value++
  } else {
    currentMonth.value++
  }
  reloadMonthEvents()
}

function goToday(): void {
  const businessToday = calendarBusinessToday()
  currentMonth.value = businessToday.month
  currentYear.value = businessToday.year
  selectedDate.value = null
  reloadMonthEvents()
}

function selectDay(cell: (typeof calendarCells.value)[0]): void {
  if (cell.month === currentMonth.value) {
    selectedDate.value = { year: cell.year, month: cell.month, day: cell.day }
  }
}

</script>

<style scoped>
.calendar-view { display: flex; flex-direction: column; gap: 16px; min-height: 100%; }

.view-header {
  display: flex; align-items: center; justify-content: space-between;
}
.header-controls { display: flex; align-items: center; gap: 12px; }
.nav-btn {
  width: 32px; height: 32px; border-radius: var(--radius-md);
  border: 1px solid var(--border-subtle); background: var(--surface-2);
  color: var(--ink-secondary); cursor: pointer; font-size: 18px;
  transition: all var(--duration-fast);
}
.nav-btn:hover { border-color: var(--brand); color: var(--brand); }
.month-label { font-size: 15px; color: var(--ink); font-weight: 500; min-width: 100px; text-align: center; }
.today-btn {
  padding: 6px 16px; border-radius: var(--radius-md);
  border: 1px solid var(--brand); background: var(--brand-soft);
  color: var(--brand); cursor: pointer; font-size: 13px;
  transition: all var(--duration-fast);
}
.today-btn:hover { background: var(--brand); color: white; }

.calendar-grid { flex: 0 0 auto; overflow: visible; display: flex; flex-direction: column; }
.weekday-row { display: grid; grid-template-columns: repeat(7, 1fr); margin-bottom: 8px; }
.weekday { text-align: center; font-size: 12px; color: var(--ink-muted); padding: 8px; font-weight: 500; }

.days-grid { flex: 0 0 auto; display: grid; grid-template-columns: repeat(7, 1fr); grid-template-rows: repeat(6, minmax(72px, auto)); gap: 2px; }
.day-cell {
  padding: 6px; border-radius: var(--radius-sm); cursor: pointer;
  border: 1px solid transparent; transition: all var(--duration-fast);
  display: flex; flex-direction: column;
}
.day-cell:hover { border-color: var(--border-active); background: var(--brand-soft); }
.day-cell.otherMonth { opacity: 0.3; }
.day-cell.today { border-color: var(--brand); background: var(--brand-soft); }
.day-cell.hasEvent::after { content: ''; }
.day-num { font-size: 13px; font-weight: 500; color: var(--ink-secondary); }
.today .day-num { color: var(--brand); font-weight: 700; }
.day-events { display: flex; gap: 3px; margin-top: 4px; flex-wrap: wrap; }
.day-event-dot { width: 6px; height: 6px; border-radius: 50%; }
.more-events { font-size: 10px; color: var(--ink-muted); }

.event-panel { max-height: 240px; overflow-y: auto; }
.panel-header { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; }
.panel-header h3 { font-size: 14px; color: var(--brand); margin: 0; }
.close-btn { background: none; border: none; color: var(--ink-muted); cursor: pointer; font-size: 16px; }
.close-btn:hover { color: var(--brand); }
.empty-events { color: var(--ink-muted); font-size: 13px; text-align: center; padding: 20px; }
.event-list { display: flex; flex-direction: column; gap: 8px; }
.event-card { display: flex; align-items: center; gap: 12px; padding: 8px 12px; background: var(--surface-2); border-radius: var(--radius-md); }
.event-color { width: 4px; height: 32px; border-radius: 2px; flex-shrink: 0; }
.event-info { flex: 1; }
.event-title { font-size: 13px; color: var(--ink); font-weight: 500; }
.event-time { font-size: 11px; color: var(--ink-muted); margin-top: 2px; }

.cal-list-bar{display:flex;align-items:center;gap:8px;flex-wrap:wrap;padding:10px 16px}
.cll-title{font-size:13px;color:var(--ink-muted)}
.cll-error{font-size:12px;color:var(--color-danger)}
.cll-tab{padding:4px 12px;border-radius:12px;border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-secondary);cursor:pointer;font-size:12px}
.cll-tab.on{border-color:var(--brand);color:var(--brand);background:var(--brand-soft)}
.cll-note{font-size:12px;color:var(--ink-muted)}
.cll-chip{padding:2px 10px;border-radius:10px;border-left:3px solid var(--brand);background:var(--surface-2);color:var(--ink);font-size:12px;cursor:pointer}
.cll-chip.on{background:var(--brand-soft);box-shadow:0 0 8px var(--brand-soft)}
.cal-messages{display:flex;flex-direction:column;gap:8px}
.msg-form{display:grid;grid-template-columns:1fr 2fr auto;gap:8px;align-items:center}
.event-body{font-size:12px;color:var(--ink-secondary);margin-top:2px}
@media (max-width: 720px) { .msg-form{grid-template-columns:1fr} }
.cal-chip-row{display:flex;flex-wrap:wrap;gap:8px;padding:8px 16px 0}
.cal-chip{padding:3px 12px;border-radius:999px;border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-secondary);font-size:12px;cursor:pointer;max-width:220px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.cal-chip:hover{border-color:var(--brand);color:var(--brand)}
.cal-chip.on{background:var(--brand-soft);color:var(--brand);border-color:var(--brand)}
.event-mgr{display:flex;flex-direction:column;gap:12px}
.evt-form{display:flex;gap:8px;flex-wrap:wrap;align-items:center}
.evt-input{padding:6px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink);font-size:12px}
.evt-del{margin-left:8px;padding:4px 8px;border-radius:var(--radius-sm);border:1px solid var(--border-subtle);background:var(--surface-2);color:var(--ink-muted);cursor:pointer;font-size:11px}
.evt-del:hover{border-color:var(--brand);color:var(--brand)}

@media (max-width: 768px) {
  .view-header { flex-direction: column; gap: 8px; }
  .day-num { font-size: 11px; }
}
/* R300 B3：日程域 AI 令牌覆盖。 */
.page-shell.calendar-view { transition: background var(--duration-fast) var(--ease-out); }
.page-shell .view-header { background: var(--surface); border: 1px solid var(--hairline); backdrop-filter: none; border-radius: var(--space-4); }
.page-shell .days-grid { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: var(--space-2); }
.page-shell .day-cell { background: var(--surface); border: 1px solid var(--hairline); border-radius: var(--space-2); min-height: 72px; transition: transform var(--duration-fast) var(--ease-out), box-shadow var(--duration-fast) var(--ease-out); }
.page-shell .day-cell:hover { transform: translateY(-2px); box-shadow: var(--shadow-elev-2); }
.page-shell .day-cell.today { background: var(--surface); border-color: var(--brand); box-shadow: var(--shadow-elev-1); }
.page-shell .cal-scope,
.page-shell .calendar-grid,
.page-shell .event-panel,
.page-shell .event-mgr { background: var(--surface); border: 1px solid var(--hairline); backdrop-filter: none; border-radius: var(--space-4); }
.page-shell .cll-tab.on,
.page-shell .today-btn { background: var(--brand); color: #fff; border-color: transparent; }
.page-shell .cal-create-wrap { margin-top: var(--space-4); display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-4); }
.page-shell .cal-create-entry { transition: transform var(--duration-fast) var(--ease-out), box-shadow var(--duration-fast) var(--ease-out); }
.page-shell .cal-create-entry:hover { transform: translateY(-1px); box-shadow: var(--shadow-elev-1); }
.page-shell .cal-create-form { display: flex; flex-wrap: wrap; align-items: flex-end; gap: var(--space-4); border-radius: var(--space-4); background: var(--surface); border: 1px solid var(--hairline); }
.page-shell .cal-create-label { display: flex; flex-direction: column; gap: var(--space-2); font-size: 12px; color: var(--ink-secondary); }
.page-shell .cal-create-input,
.page-shell .cal-create-color { border: 1px solid var(--border-subtle); border-radius: var(--space-2); padding: 6px 10px; background: var(--surface); color: var(--ink); }
.page-shell .cal-create-cancel { border: 1px solid var(--border-subtle); border-radius: var(--space-2); padding: 7px 12px; background: transparent; color: var(--ink-secondary); }
</style>
