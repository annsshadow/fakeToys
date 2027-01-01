<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 日历（阶段 G / F3）——我的日历 + 今日/本周日程。
 *
 * 契约注意（实测后端 u2::event_list_filter）：`PUT event/list/filter` 只读
 * body 的 `calendarId` / `title`，**不支持时间范围**，且返回行是 snake_case
 * （`calendar_id` / `start_time` / `end_time` / `all_day` / `createor`）。
 * 因此时间范围在客户端按 start_time 过滤。
 */
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { type CalendarRow, calendarApi } from '@/services'
import { useSession } from '@/store/session'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { parseServerDate } from '@/utils/datetime'
import { createLatestGate } from '@/utils/latest'
import { describeLoadError } from '@/utils/loadList'
import { normalizeCalendarRows } from './calendarEnvelope'
import { validateEventTimeRange } from './eventTime'

interface EventRow {
  id?: string
  title?: string
  content?: string
  location?: string
  calendar_id?: string
  calendarId?: string
  start_time?: string
  startTime?: string
  end_time?: string
  endTime?: string
  all_day?: boolean
  [key: string]: unknown
}

type RangeKey = 'today' | 'week'
const ranges: Array<{ key: RangeKey; label: string }> = [
  { key: 'today', label: '今日' },
  { key: 'week', label: '本周' },
]

const range = ref<RangeKey>('today')
const session = useSession()
const calendars = ref<CalendarRow[]>([])
const events = ref<EventRow[]>([])
const loading = ref(false)
const loadError = ref('')
// 页签切换/刷新的在途列表请求只认最新一次，与详情门分离，见 utils/latest。
const listGate = createLatestGate()
const eventsView = computed(() => {
  if (loading.value && events.value.length === 0) return 'loading'
  if (loadError.value && events.value.length === 0) return 'error'
  if (events.value.length === 0) return 'empty'
  return 'list'
})

// 新建事件（core calendar event/create）——移动端三端配合
const composing = ref(false)
const creating = ref(false)
const removing = ref(false)
const form = ref({ calendarId: '', title: '', startTime: '', endTime: '', location: '' })

// 新建日历（core calendar entity/create）：干净数据下先建日历才能保存事件
const creatingCalendar = ref(false)
const showCalendarForm = ref(false)
const newCalendarName = ref('')
function toggleCalendarForm(): void {
  showCalendarForm.value = !showCalendarForm.value
}
async function submitCalendar(): Promise<void> {
  const name = newCalendarName.value.trim()
  if (!name) {
    uni.showToast({ title: '请输入日历名称', icon: 'none' })
    return
  }
  if (creatingCalendar.value) return
  creatingCalendar.value = true
  try {
    const resp = await calendarApi.create(name)
    const created = (resp?.data ?? null) as CalendarRow | null
    if (created) calendars.value = [created, ...calendars.value]
    if (created) form.value.calendarId = String(created?.id ?? '')
    newCalendarName.value = ''
    showCalendarForm.value = false
    uni.showToast({ title: '日历已创建', icon: 'success' })
    void load()
  } catch {
    uni.showToast({ title: '创建日历失败', icon: 'none' })
  } finally {
    creatingCalendar.value = false
  }
}
function toggleCompose(): void {
  composing.value = !composing.value
  if (composing.value && !form.value.calendarId && calendars.value[0]) {
    form.value.calendarId = String(calendars.value[0].id ?? '')
  }
}
async function submitEvent(): Promise<void> {
  if (creating.value) return
  const f = form.value
  if (!f.calendarId || !f.title || !f.startTime || !f.endTime) {
    uni.showToast({ title: '日历/标题/起止时间必填', icon: 'none' })
    return
  }
  const timeRangeError = validateEventTimeRange(f.startTime, f.endTime)
  if (timeRangeError) {
    uni.showToast({
      title: timeRangeError === 'end-before-start' ? '结束时间不能早于开始时间' : '时间格式不正确',
      icon: 'none',
    })
    return
  }
  creating.value = true
  try {
    await calendarApi.coreEventCreate({
      calendarId: f.calendarId,
      title: f.title,
      startTime: f.startTime,
      endTime: f.endTime,
      location: f.location || undefined,
    })
    uni.showToast({ title: '事件已创建', icon: 'success' })
    composing.value = false
    form.value = { calendarId: f.calendarId, title: '', startTime: '', endTime: '', location: '' }
    void load()
  } catch {
    uni.showToast({ title: '创建失败', icon: 'none' })
  } finally {
    creating.value = false
  }
}
async function removeEvent(e: EventRow): Promise<void> {
  const id = String(e.id ?? '')
  if (!id || removing.value) return
  // 删除不可恢复：先确认，再调接口；整个确认+请求期间加守卫，避免连点开多个确认框。
  removing.value = true
  try {
    const confirmed = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title: '删除事件',
        content: '删除后不可恢复，确定继续？',
        success: (m) => resolve(Boolean(m.confirm)),
        fail: () => resolve(false),
      })
    })
    if (!confirmed) return
    await calendarApi.coreEventRemove(id)
    uni.showToast({ title: '已删除', icon: 'success' })
    detail.value = null
    void load()
  } catch {
    uni.showToast({ title: '删除失败', icon: 'none' })
  } finally {
    removing.value = false
  }
}

// 日历改名/删除：与「我的日历」list/my 同源（CAL_CALENDAR），只允许操作自己建的日历。
const renamingId = ref('')
const renameName = ref('')
const renameBusy = ref(false)
const removingCalendar = ref(false)
function calendarName(c: CalendarRow): string {
  const name = String(c.name ?? '').trim()
  return name || '未命名日历'
}
function isOwnCalendar(c: CalendarRow): boolean {
  const owner = String(c.createor ?? '')
  return Boolean(owner) && owner === String(session.user?.unique ?? '')
}
function toggleRename(c: CalendarRow): void {
  const id = String(c.id ?? '')
  if (!id) return
  if (renamingId.value === id) {
    cancelRename()
    return
  }
  renamingId.value = id
  renameName.value = String(c.name ?? '')
}
function cancelRename(): void {
  renamingId.value = ''
  renameName.value = ''
}
async function submitRename(c: CalendarRow): Promise<void> {
  const id = String(c.id ?? '')
  if (!id || renameBusy.value) return
  const name = renameName.value.trim()
  if (!name) {
    uni.showToast({ title: '日历名称不能为空', icon: 'none' })
    return
  }
  renameBusy.value = true
  try {
    await calendarApi.rename(id, name)
    uni.showToast({ title: '日历已改名', icon: 'success' })
    cancelRename()
    void load()
  } catch {
    uni.showToast({ title: '改名失败', icon: 'none' })
  } finally {
    renameBusy.value = false
  }
}
async function removeCalendar(c: CalendarRow): Promise<void> {
  const id = String(c.id ?? '')
  if (!id || removingCalendar.value) return
  // 删除不可恢复：先确认，再调接口；整个确认+请求期间加守卫，避免连点开多个确认框。
  removingCalendar.value = true
  try {
    const confirmed = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title: '删除日历',
        content: '删除后该日历不再出现在「我的日历」里，其下日程也将无法从本页查看，确定继续？',
        success: (m) => resolve(Boolean(m.confirm)),
        fail: () => resolve(false),
      })
    })
    if (!confirmed) return
    await calendarApi.remove(id)
    uni.showToast({ title: '日历已删除', icon: 'success' })
    if (form.value.calendarId === id) form.value.calendarId = ''
    void load()
  } catch {
    uni.showToast({ title: '删除失败', icon: 'none' })
  } finally {
    removingCalendar.value = false
  }
}

function startOfDay(d: Date): Date {
  const x = new Date(d)
  x.setHours(0, 0, 0, 0)
  return x
}
function rangeBounds(): { from: number; to: number } {
  const now = new Date()
  const from = startOfDay(now)
  if (range.value === 'today') {
    const to = new Date(from)
    to.setDate(to.getDate() + 1)
    return { from: from.valueOf(), to: to.valueOf() }
  }
  // 本周：以周一为首日
  const monday = new Date(from)
  const dow = (monday.getDay() + 6) % 7
  monday.setDate(monday.getDate() - dow)
  const nextMonday = new Date(monday)
  nextMonday.setDate(nextMonday.getDate() + 7)
  return { from: monday.valueOf(), to: nextMonday.valueOf() }
}
function startMs(e: EventRow): number {
  const raw = e.start_time ?? e.startTime
  if (!raw) return Number.NaN
  // 时间窗筛选与排序同样不能用 new Date 直接吞服务端字符串：
  // iOS 上会得到 NaN，所有日程都被过滤掉、页面显示「暂无日程」。
  return parseServerDate(raw)?.valueOf() ?? Number.NaN
}

async function load(): Promise<void> {
  const token = listGate.begin()
  loading.value = true
  loadError.value = ''
  try {
    const cals = await calendarApi.myCalendars()
    if (!listGate.isLatest(token)) return
    // 真接口 data 是 {myCalendars,unitCalendars} 对象，运行时归一化防 .map 崩溃
    calendars.value = normalizeCalendarRows(cals.data)
    const all: EventRow[] = []
    // issue-585：替代原 calendarApi.eventsFilter({ calendarId: c.id }) 单次取首屏；
    // 事件列表默认每页 100 条且按 start_time 升序，历史日程会把今日/本周挤出首页，
    // 故按 count/size 逐页拉完每份日历（带请求上限），任一页失败由 allSettled 记为部分失败并提示。
    const fetchAllEvents = async (calendarId: unknown): Promise<EventRow[]> => {
      const rows: EventRow[] = []
      const PAGE_SIZE = 100
      for (let p = 1; p <= 100; p++) {
        const req = calendarApi.eventsFilter({ calendarId, page: p, size: PAGE_SIZE })
        const r = await req
        const batch = ((r?.data ?? []) as EventRow[]) || []
        rows.push(...batch)
        const total = typeof r?.count === 'number' ? r.count : null
        const pageLen = typeof r?.size === 'number' && r.size > 0 ? r.size : PAGE_SIZE
        if (batch.length < pageLen) break
        if (total !== null && rows.length >= total) break
      }
      return rows
    }
    // 并行拉取各日历事件（后端 filter 只按 calendarId 过滤），再在客户端做时间窗筛选；
    // allSettled 保持「单个日历失败不影响其余」语义且结果按日历序拼接。
    const responses = await Promise.allSettled(
      calendars.value.map((c) => fetchAllEvents(c.id)),
    )
    if (!listGate.isLatest(token)) return
    for (const r of responses) {
      if (r.status === 'fulfilled') {
        all.push(...r.value)
      }
    }
    const failed = responses.find((r) => r.status === 'rejected')
    if (failed && failed.status === 'rejected') {
      loadError.value = describeLoadError('部分日历日程加载失败', failed.reason)
    }
    const { from, to } = rangeBounds()
    events.value = all
      .filter((e) => {
        const ms = startMs(e)
        return Number.isFinite(ms) && ms >= from && ms < to
      })
      .sort((a, b) => startMs(a) - startMs(b))
  } catch (e) {
    // 过期请求的错误不显示、也不提前清掉新请求的 loading。
    if (!listGate.isLatest(token)) return
    // 刷新失败保留上一次的日历与日程，不当成空日程。
    loadError.value = describeLoadError('日程加载失败', e)
  } finally {
    if (listGate.isLatest(token)) loading.value = false
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  void load()
})

function switchRange(key: RangeKey): void {
  if (range.value === key) return
  range.value = key
  void load()
}

// 事件详情（event/{id}）：移动端在列表内展开，避免多跳一层页面
const detail = ref<EventRow | null>(null)
const detailLoading = ref(false)
const detailGate = createLatestGate()

async function openEvent(e: EventRow): Promise<void> {
  const id = String(e.id ?? '')
  if (!id) return
  const token = detailGate.begin()
  detailLoading.value = true
  detail.value = null
  try {
    const resp = await calendarApi.eventDetail(id)
    if (!detailGate.isLatest(token)) return
    detail.value = ((resp as { data?: EventRow }).data ?? e) as EventRow
  } catch {
    if (!detailGate.isLatest(token)) return
    detail.value = e
  } finally {
    if (detailGate.isLatest(token)) detailLoading.value = false
  }
}

function fmtTime(e: EventRow): string {
  const s = e.start_time ?? e.startTime
  const t = e.end_time ?? e.endTime
  const f = (v: unknown): string => {
    if (!v) return ''
    // iOS WebView 不认「YYYY-MM-DD HH:mm:ss」，必须经 parseServerDate 显式构造。
    const d = parseServerDate(v)
    if (!d) return String(v)
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
  }
  const a = f(s)
  const b = f(t)
  if (!a && !b) return '全天'
  return b ? `${a} - ${b}` : a
}

const emptyText = computed(() => (range.value === 'today' ? '今日暂无日程' : '本周暂无日程'))
</script>


<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">日程</view>
      <view class="o2-title">日历</view>
      <view class="o2-subtitle">我的日历与事件 · 时间按输入照实显示</view>
    </view>
    <view class="calendar-section" role="region" aria-label="日历与事件操作">
      <view class="o2-tabs">
        <view v-for="r in ranges" :key="r.key" class="o2-tab" :class="{ 'is-active': range === r.key }" role="button" tabindex="0" :aria-label="r.label" @tap="switchRange(r.key)" @keydown.enter="switchRange(r.key)" @keydown.space.prevent="switchRange(r.key)">
          {{ r.label }}
        </view>
      </view>

      <view class="sub-row">
        <text class="sub">我的日历 {{ calendars.length }} 个</text>
        <view class="sub-actions">
          <text class="calendar-create-btn ai-brand-fill" role="button" tabindex="0" aria-label="新建日历" @tap="toggleCalendarForm" @keydown.enter.prevent="toggleCalendarForm" @keydown.space.prevent="toggleCalendarForm">+新建日历</text>
          <text class="compose-btn" role="button" tabindex="0" :aria-label="composing ? '取消新建事件' : '新建事件'" @tap="toggleCompose" @keydown.enter="toggleCompose" @keydown.space.prevent="toggleCompose">{{ composing ? '取消' : '+ 新建' }}</text>
        </view>
      </view>

      <view v-if="calendars.length" class="cal-list" aria-label="我的日历列表">
        <view v-for="c in calendars" :key="String(c.id)" class="card cal-item">
          <view class="cal-item-head">
            <text class="cal-name">{{ calendarName(c) }}</text>
            <view v-if="isOwnCalendar(c)" class="cal-actions">
              <button class="c-cal-action" role="button" tabindex="0" :aria-label="'改名 ' + calendarName(c)" @tap="toggleRename(c)">改名</button>
              <button class="c-cal-action is-danger" role="button" tabindex="0" :aria-label="'删除 ' + calendarName(c)" @tap="removeCalendar(c)">删除</button>
            </view>
          </view>
          <view v-if="renamingId === String(c.id)" class="cal-rename">
            <input v-model="renameName" class="c-input" placeholder="日历名称" aria-label="修改后的日历名称" />
            <view class="cal-rename-actions">
              <button class="c-submit" :class="{ disabled: renameBusy }" role="button" tabindex="0" aria-label="保存日历名称" @tap="submitRename(c)">保存</button>
              <button class="c-cancel" role="button" tabindex="0" aria-label="取消改名" @tap="cancelRename()">取消</button>
            </view>
          </view>
        </view>
      </view>

      <view v-if="showCalendarForm" class="card calendar-create-form">
        <input v-model="newCalendarName" class="c-input" placeholder="日历名称" aria-label="日历名称" />
        <view class="c-submit" :class="{ disabled: creatingCalendar }" role="button" tabindex="0" aria-label="创建日历" @tap="submitCalendar" @keydown.enter="submitCalendar" @keydown.space.prevent="submitCalendar">创建日历</view>
      </view>

      <view v-if="composing" class="card compose">
        <picker
          :range="calendars"
          range-key="name"
          aria-label="日历选择"
          @change="(ev:any)=>{ const c = calendars[Number(ev.detail.value)]; if (c) form.calendarId = String(c.id ?? '') }"
        >
          <view class="picker">日历：{{ (calendars.find(c=>String(c.id)===form.calendarId)?.name) || '请选择' }}</view>
        </picker>
        <input v-model="form.title" class="c-input" placeholder="事件标题" aria-label="事件标题" />
        <input v-model="form.startTime" class="c-input" placeholder="开始 2026-09-22 09:00" aria-label="开始时间" />
        <input v-model="form.endTime" class="c-input" placeholder="结束 2026-09-22 10:00" aria-label="结束时间" />
        <input v-model="form.location" class="c-input" placeholder="地点（可选）" aria-label="地点" />
        <view class="c-submit" :class="{ disabled: creating }" role="button" tabindex="0" aria-label="保存事件" @tap="submitEvent" @keydown.enter="submitEvent" @keydown.space.prevent="submitEvent">保存事件</view>
      </view>

    </view>
    <view class="calendar-section" role="region" aria-label="日程列表">
      <view v-if="eventsView === 'loading'" class="ai-skeleton-list" aria-hidden="true">
        <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
        <view class="ai-skeleton-line short"></view>
      </view>
      <view v-else-if="eventsView === 'error'" class="o2-error-banner">
        <view class="o2-error-text">{{ loadError }}</view>
        <view class="o2-retry" role="button" tabindex="0" aria-label="重新加载日程" @tap="load()" @keydown.enter="load()" @keydown.space.prevent="load()">重试</view>
      </view>
      <view v-else-if="eventsView === 'empty'" class="o2-empty-guide">{{ emptyText }}</view>
      <view v-if="loadError && events.length > 0" class="tip tip-error error-banner">
        <text class="o2-error-text">{{ loadError }}</text>
        <view class="o2-retry" role="button" tabindex="0" aria-label="重新加载日程" @tap="load()" @keydown.enter="load()" @keydown.space.prevent="load()">重试</view>
      </view>

      <view v-for="e in events" :key="e.id" class="card" role="button" tabindex="0" :aria-label="'查看 ' + (e.title || '未命名日程') + ' 详情'" @tap="openEvent(e)" @keydown.enter="openEvent(e)" @keydown.space.prevent="openEvent(e)">
        <view class="row">
          <text class="time">{{ fmtTime(e) }}</text>
          <text class="title">{{ e.title || '未命名日程' }}</text>
        </view>
        <view v-if="e.location" class="meta">📍 {{ e.location }}</view>
        <view v-if="e.content" class="content">{{ e.content }}</view>
      </view>

    </view>
    <view class="calendar-section" role="region" aria-label="日程详情">
      <view v-if="detailLoading" class="ai-skeleton-list" aria-hidden="true">
        <view class="ai-skeleton-line"></view>
        <view class="ai-skeleton-line short"></view>
      </view>
      <view v-else-if="detail" class="card detail">
        <view class="detail-head">
          <text class="title">{{ detail.title || '未命名日程' }}</text>
          <text class="detail-close" role="button" tabindex="0" aria-label="关闭日程详情" @tap="detail = null" @keydown.enter="detail = null" @keydown.space.prevent="detail = null">关闭</text>
        </view>
        <view class="meta">{{ fmtTime(detail) }}</view>
        <view v-if="detail.location" class="meta">📍 {{ detail.location }}</view>
        <view v-if="detail.content" class="content">{{ detail.content }}</view>
        <view class="c-remove" :class="{ disabled: removing }" role="button" tabindex="0" :aria-label="'删除 ' + (detail.title || '未命名日程')" @tap="removeEvent(detail)" @keydown.enter="removeEvent(detail)" @keydown.space.prevent="removeEvent(detail)">删除事件</view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 24rpx;
  box-sizing: border-box;
}
.tabs {
  display: flex;
  gap: 12rpx;
  margin-bottom: 16rpx;
}
.tab {
  flex: 1;
  text-align: center;
  padding: 16rpx 0;
  font-size: 28rpx;
  color: var(--color-text-body);
  background: var(--color-surface);
  border-radius: 12rpx;
}
.tab.on {
  background: var(--color-primary);
  color: var(--color-surface);
  font-weight: 600;
}
.sub {
  font-size: 24rpx;
  color: var(--color-text-secondary);
  margin-bottom: 20rpx;
}
.card {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 24rpx;
  margin-bottom: 20rpx;
}
.row {
  display: flex;
  align-items: baseline;
  gap: 16rpx;
}
.time {
  font-size: 26rpx;
  color: var(--color-primary);
  font-weight: 600;
  min-width: 150rpx;
}
.title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.meta {
  margin-top: 10rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.content {
  margin-top: 12rpx;
  font-size: 26rpx;
  color: var(--color-text-body);
  line-height: 1.5;
}
.tip {
  color: var(--color-text-secondary);
  font-size: 26rpx;
  text-align: center;
  padding: 80rpx 0;
}
.tip-error {
  color: var(--color-error);
  padding: 40rpx 0;
}
.error-text {
  display: block;
  margin-bottom: 12rpx;
  line-height: 1.5;
}
.retry-btn {
  display: inline-block;
  padding: 8rpx 28rpx;
  border-radius: 24rpx;
  border: 1rpx solid var(--color-error);
  color: var(--color-error);
  font-size: 26rpx;
}
.error-banner {
  padding: 24rpx 32rpx;
  background: var(--color-error-tint);
  border-radius: 12rpx;
  margin-bottom: 20rpx;
}
.detail-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
}
.detail-close {
  font-size: 26rpx;
  color: var(--color-primary);
}
.sub-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 20rpx;
}
.compose-btn {
  font-size: 26rpx;
  color: var(--color-primary);
  font-weight: 600;
}
.sub-actions {
  display: flex;
  align-items: center;
  gap: 16rpx;
}
.calendar-create-btn {
  font-size: 24rpx;
  color: var(--color-surface);
  font-weight: 600;
  padding: 8rpx 16rpx;
  border-radius: 999rpx;
}
.calendar-create-form {
  display: flex;
  flex-direction: column;
  gap: 16rpx;
}
.compose {
  display: flex;
  flex-direction: column;
  gap: 16rpx;
}
.picker {
  font-size: 26rpx;
  color: var(--color-text-primary);
  padding: 16rpx;
  background: var(--color-bg-page);
  border-radius: 12rpx;
}
.c-input {
  font-size: 26rpx;
  padding: 16rpx;
  background: var(--color-bg-page);
  border-radius: 12rpx;
}
.c-submit {
  text-align: center;
  padding: 18rpx 0;
  background: var(--color-primary);
  color: var(--color-surface);
  font-size: 28rpx;
  font-weight: 600;
  border-radius: 12rpx;
}
.c-submit.disabled,
.c-remove.disabled {
  opacity: 0.6;
  pointer-events: none;
}
.c-remove {
  margin-top: 16rpx;
  text-align: center;
  padding: 14rpx 0;
  border: 1rpx solid var(--color-error);
  color: var(--color-error);
  font-size: 26rpx;
  border-radius: 12rpx;
}

.cal-list {
  margin-top: 8rpx;
}
.cal-item {
  margin-top: 12rpx;
  padding: 18rpx 20rpx;
}
.cal-item-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
}
.cal-name {
  font-size: 28rpx;
  font-weight: 600;
}
.cal-actions {
  display: flex;
  gap: 12rpx;
}
.c-cal-action {
  margin: 0;
  padding: 8rpx 18rpx;
  font-size: 24rpx;
  line-height: 1.4;
  border-radius: 8rpx;
  border: 1rpx solid var(--color-primary);
  color: var(--color-primary);
  background: transparent;
}
.c-cal-action::after {
  border: none;
}
.c-cal-action.is-danger {
  border-color: var(--color-error);
  color: var(--color-error);
}
.cal-rename {
  margin-top: 12rpx;
  display: flex;
  flex-direction: column;
  gap: 12rpx;
}
.cal-rename-actions {
  display: flex;
  align-items: center;
  gap: 12rpx;
}
.c-cancel {
  flex: 1;
  margin: 0;
  padding: 14rpx 0;
  font-size: 26rpx;
  border-radius: 12rpx;
  border: 1rpx solid var(--color-text-secondary);
  color: var(--color-text-secondary);
  background: transparent;
}
.c-cancel::after {
  border: none;
}
</style>
