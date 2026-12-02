<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { processApi } from '@/services'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { feedback, onceAction } from '@/ux/actionFeedback'
import { createLatestGate } from '@/utils/latest'
import { describeLoadError } from '@/utils/loadList'
import { describeProcessError, loadProcessPage, mergeProcessRows } from './processList'

type TabKey = 'pending' | 'done' | 'started'
const tabs: { key: TabKey; label: string }[] = [
  { key: 'pending', label: '待办' },
  { key: 'done', label: '已办' },
  { key: 'started', label: '我发起' },
]
const active = ref<TabKey>('pending')
const rows = ref<Record<string, unknown>[]>([])
const page = ref(1)
const hasMore = ref(false)
const loadError = ref('')
const loading = ref(false)
const loadingMore = ref(false)
const busy = ref(false)
// 页签/加载更多的在途请求只认最新一次，见 utils/latest。
const pageGate = createLatestGate()
const detailGate = createLatestGate()

// 详情浮层：附件 / 流转记录 / 工作日志（按 work 维度拉取真实后端能力）
const detailOpen = ref(false)
const detailTitle = ref('')
const detailLoading = ref(false)
const detailAttachments = ref<Record<string, unknown>[]>([])
const detailRecords = ref<Record<string, unknown>[]>([])
const detailWorklogs = ref<Record<string, unknown>[]>([])
const detailError = ref('')
const detailTarget = ref<{ row: Record<string, unknown>; i: number } | null>(null)

function workIdOf(row: Record<string, unknown>): string {
  for (const k of ['work', 'workId', 'id']) {
    const v = row[k]
    if (typeof v === 'string' && v) return v
  }
  return ''
}

async function openDetail(row: Record<string, unknown>, i: number) {
  const id = workIdOf(row)
  if (!id) return
  const token = detailGate.begin()
  detailOpen.value = true
  detailTitle.value = titleOf(row, i)
  detailTarget.value = { row, i }
  detailLoading.value = true
  detailError.value = ''
  detailAttachments.value = []
  detailRecords.value = []
  detailWorklogs.value = []
  const settle = async <T>(p: Promise<{ data?: T[] }>, label: string): Promise<T[]> => {
    try {
      return (await p).data ?? []
    } catch (e) {
      // 单节失败置空不该静默：记下第一条错误，详情浮层顶部统一展示。
      if (!detailError.value && detailGate.isLatest(token)) detailError.value = describeLoadError(label, e)
      return []
    }
  }
  const [att, rec, log] = await Promise.all([
    settle(processApi.attachments(id), '附件加载失败'),
    settle(processApi.records(id), '流转记录加载失败'),
    settle(processApi.worklogs(id), '工作日志加载失败'),
  ])
  if (!detailGate.isLatest(token)) return
  detailAttachments.value = att
  detailRecords.value = rec
  detailWorklogs.value = log
  detailLoading.value = false
}

function retryDetail() {
  const target = detailTarget.value
  if (target) void openDetail(target.row, target.i)
}

function closeDetail() {
  detailGate.begin()
  detailOpen.value = false
  detailLoading.value = false
  detailError.value = ''
  detailTarget.value = null
}

function textOf(row: Record<string, unknown>, keys: string[], fallback = ''): string {
  for (const k of keys) {
    const v = row[k]
    if (typeof v === 'string' && v) return v
  }
  return fallback
}

function isRawProcessKey(value: string): boolean {
  return (
    /^start:/i.test(value) ||
    /^(?:s3-process-|work-|work-reject-|probe-w-|task-|process-|node-|job-|snap-|activity-|reply-|data-)/i.test(
      value,
    ) ||
    /^[0-9a-f][0-9a-f-]{15,}$/i.test(value)
  )
}
function shortId(value: string): string {
  return value.length > 24 ? `${value.slice(0, 12)}…${value.slice(-8)}` : value
}
function titleOf(row: Record<string, unknown>, i: number): string {
  const candidates: string[] = []
  for (const k of ['title', 'subject', 'processName', 'work', 'workId', 'id']) {
    const v = row[k]
    if (typeof v === 'string' && v) candidates.push(v)
  }
  const raw = candidates[0] ?? ''
  if (/^start:/i.test(raw) || /^s3-process/i.test(raw)) {
    const rest = raw
      .replace(/^start:[\s\S]*?(?=work-|task-|process-|node-|job-|snap-|activity-|reply-|data-|[0-9a-f]{16,})/i, '')
      .replace(/^start:[\s:：]*/i, '')
      .replace(/^s3-process[\s:：]*/i, '')
    const workPart = rest.match(/\b(?:work|work-reject|task|process|node|job|snap)-[^\s]+/i)?.[0]
    const name = workPart ? rest.slice(0, rest.indexOf(workPart)).trim() : rest.trim()
    if (name && !isRawProcessKey(name)) return name
    return 'S3 运行闭环'
  }
  const readable = candidates.find((v) => !isRawProcessKey(v))
  if (readable) return readable
  if (/^start:/i.test(raw) || /^s3-process/i.test(raw)) return 'S3 运行闭环'
  if (raw.startsWith('work-reject-')) return '退回工作'
  if (raw.startsWith('work-')) return '工作实例'
  if (/^start:/i.test(raw)) return '运行闭环'
  return `流程 #${i + 1}`
}
function taskIdOf(row: Record<string, unknown>): string {
  const id = workIdOf(row)
  return id ? shortId(id) : ''
}
function metaOf(row: Record<string, unknown>): string {
  const parts: string[] = []
  for (const k of ['applicationName', 'taskStatus', 'workStatus', 'createTime']) {
    const v = row[k]
    if (typeof v === 'string' && v) parts.push(v)
  }
  return parts.join(' · ')
}

/** 概要只消费当前详情行的真实字段：状态/应用名称显式读取，不按 metaOf 位置拆分；无字段时显式空态不造假。 */
const detailSummary = computed(() => {
  const row = detailTarget.value?.row
  const status = row ? (row.taskStatus ?? row.workStatus) : undefined
  const statusText = typeof status === 'string' ? status : ''
  const applicantText = row && typeof row.applicationName === 'string' ? row.applicationName : ''
  return {
    status: statusText,
    applicant: applicantText,
    hasMeta: Boolean(statusText || applicantText),
  }
})

/** 详情动作大按钮复用同一审批入口，保留 busy / 意见弹窗 / 幂等守卫，不新增端点。 */
function actDetail(action: 'approve' | 'reject') {
  const row = detailTarget.value?.row
  if (!row) return
  act(row, action)
}


function fetchPage(tab: TabKey, targetPage: number, size: number) {
  return tab === 'pending'
    ? processApi.pendingList(targetPage, size)
    : tab === 'done'
      ? processApi.completedList(targetPage, size)
      : processApi.startedList(targetPage, size)
}

async function loadFirst() {
  // 页签切得快时旧请求会晚到：只认最新一次，过期响应不写 rows/hasMore。
  const token = pageGate.begin()
  const targetTab = active.value
  loading.value = true
  loadError.value = ''
  try {
    const result = await loadProcessPage<Record<string, unknown>>(fetchPage, targetTab, 1)
    if (!pageGate.isLatest(token)) return
    rows.value = mergeProcessRows<Record<string, unknown>>([], result.rows)
    page.value = result.page
    hasMore.value = result.hasMore
  } catch (e) {
    if (!pageGate.isLatest(token)) return
    // 失败与「真的没有待办」必须可区分，不能静默清空成空列表。
    rows.value = []
    hasMore.value = false
    loadError.value = describeProcessError('流程加载失败', e)
  } finally {
    if (pageGate.isLatest(token)) loading.value = false
  }
}

async function loadMore() {
  if (loading.value || loadingMore.value || !hasMore.value) return
  const token = pageGate.begin()
  const targetTab = active.value
  loadingMore.value = true
  loadError.value = ''
  try {
    const result = await loadProcessPage<Record<string, unknown>>(fetchPage, targetTab, page.value + 1)
    // 加载期间切了页签：这一页属于旧页签，丢弃，避免把旧数据并进新列表。
    if (!pageGate.isLatest(token) || active.value !== targetTab) return
    rows.value = mergeProcessRows<Record<string, unknown>>(rows.value, result.rows)
    page.value = result.page
    hasMore.value = result.hasMore
  } catch (e) {
    if (!pageGate.isLatest(token) || active.value !== targetTab) return
    // 加载更多失败保留已加载的行，只提示错误。
    loadError.value = describeProcessError('更多流程加载失败', e)
  } finally {
    loadingMore.value = false
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  // 「发起流程」提交后 switchTab 回到本页，经存储指定打开"我发起的"。
  const stored = uni.getStorageSync('oa_process_active_tab')
  if (stored && tabs.some((t) => t.key === stored)) {
    active.value = stored as TabKey
    uni.removeStorageSync('oa_process_active_tab')
  }
  loadFirst()
})

function goStart() {
  uni.navigateTo({ url: '/pages/process/start' })
}

function switchTab(key: TabKey) {
  if (active.value === key) return
  active.value = key
  loadFirst()
}

/** 审批动作：先收集处理意见（可留空），再走 /api/task/{id}/complete|reject。 */
function act(row: Record<string, unknown>, action: 'approve' | 'reject') {
  const taskId = typeof row.id === 'string' ? row.id : ''
  if (!taskId || busy.value) return
  // 从弹窗阶段就占住守卫：否则确认框打开期间再点一次会叠出第二个弹窗。
  busy.value = true
  uni.showModal({
    title: action === 'approve' ? '审批通过' : '驳回',
    content: '填写处理意见（可选）',
    placeholder: '处理意见',
    showInput: true,
    success: (r) => {
      if (!r.confirm) {
        busy.value = false
        return
      }
      void runAction(taskId, action, r.content?.trim() || '')
    },
    fail: () => {
      busy.value = false
    },
  })
}

async function runAction(taskId: string, action: 'approve' | 'reject', opinion: string) {
  if (!onceAction(`process-${taskId}-${action}`)) return
  try {
    if (action === 'approve') await processApi.completeTask(taskId, { opinion })
    else await processApi.rejectTask(taskId, { opinion })
    feedback[action === 'approve' ? 'success' : 'error'](action === 'approve' ? '已通过' : '已驳回')
    loadFirst()
  } catch (e) {
    feedback.error(e instanceof Error ? e.message : '操作失败')
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="process-section" role="region" aria-label="流程筛选">
      <view class="tabs">
        <view v-for="t in tabs" :key="t.key" class="tab ai-brand-fill" :class="{ on: active === t.key }" role="button" tabindex="0" :aria-label="t.label" @tap="switchTab(t.key)" @keydown.enter="switchTab(t.key)" @keydown.space.prevent="switchTab(t.key)">
          {{ t.label }}
        </view>
      </view>
    </view>

    <view class="process-section" role="region" aria-label="流程列表">
      <view v-if="loading && rows.length === 0" class="skeleton" aria-hidden="true">
        <view v-for="i in 4" :key="i" class="o2-skeleton skeleton-row"></view>
      </view>
      <view v-else-if="rows.length === 0 && loadError" class="tip tip-error">
        <view class="error-text">{{ loadError }}</view>
        <view class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="loadFirst" @keydown.enter="loadFirst" @keydown.space.prevent="loadFirst">重试</view>
      </view>
      <view v-else-if="rows.length === 0" class="o2-empty">
        <view class="o2-empty-icon" aria-hidden="true"></view>
        <text class="o2-empty-text">暂无{{ tabs.find((t) => t.key === active)?.label }}</text>
      </view>
      <view v-else class="list">
        <view v-for="(row, i) in rows" :key="i" class="item o2-list-item" role="button" tabindex="0" :aria-label="titleOf(row, i)" @tap="openDetail(row, i)" @keydown.enter="openDetail(row, i)" @keydown.space.prevent="openDetail(row, i)">
          <view class="title" data-testid="h5-process-title"><text class="task-title">{{ titleOf(row, i) }}</text><text v-if="taskIdOf(row)" class="task-id">{{ taskIdOf(row) }}</text></view>
          <view class="meta">{{ metaOf(row) || ' ' }}</view>
          <view v-if="active === 'pending'" class="actions">
            <button size="mini" type="default" :disabled="busy" @tap.stop="act(row, 'reject')">
              驳回
            </button>
            <button size="mini" type="primary" :disabled="busy" @tap.stop="act(row, 'approve')">
              通过
            </button>
          </view>
        </view>
      </view>
      <view v-if="rows.length > 0" class="footer">
        <view v-if="loadError" class="tip-error footer-error">
          <text class="error-text">{{ loadError }}</text>
          <view class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="loadMore" @keydown.enter="loadMore" @keydown.space.prevent="loadMore">重试</view>
        </view>
        <view v-else-if="loadingMore">加载更多…</view>
        <view v-else-if="hasMore" class="load-more" role="button" tabindex="0" aria-label="加载更多" @tap="loadMore" @keydown.enter="loadMore" @keydown.space.prevent="loadMore">加载更多</view>
        <view v-else>已加载 {{ rows.length }} 条</view>
      </view>
    </view>

    <view class="process-section" role="region" aria-label="流程详情">
      <view v-if="detailOpen" class="mask" role="button" tabindex="0" aria-label="关闭详情" @tap="closeDetail" @keydown.enter="closeDetail" @keydown.space.prevent="closeDetail">
        <view class="sheet" @tap.stop>
          <view class="sheet-head">
            <text class="sheet-title" data-testid="h5-process-detail-title">{{ detailTitle }}</text>
            <text class="sheet-close" role="button" tabindex="0" aria-label="关闭详情" @tap="closeDetail" @keydown.enter="closeDetail" @keydown.space.prevent="closeDetail">✕</text>
          </view>
          <view v-if="detailLoading" class="skeleton skeleton-compact" aria-hidden="true">
            <view v-for="i in 3" :key="i" class="o2-skeleton skeleton-row"></view>
          </view>
          <scroll-view v-else scroll-y class="sheet-body">
            <view v-if="detailError" class="tip-error error-banner">
              <text class="error-text">{{ detailError }}</text>
              <view class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="retryDetail" @keydown.enter="retryDetail" @keydown.space.prevent="retryDetail">重试</view>
            </view>
            <view class="detail-summary">
              <text class="detail-summary-title">{{ detailTitle }}</text>
              <text class="detail-summary-meta">状态：{{ detailSummary.status || '未知' }}</text>
              <text class="detail-summary-meta">应用名称：{{ detailSummary.applicant || '未知' }}</text>
              <view v-if="!detailSummary.hasMeta" class="detail-summary-empty" role="alert">暂无可展示的关键字段</view>
            </view>
            <view class="detail-form-attachments">
              <view class="sec-title">表单 / 附件 ({{ detailAttachments.length }})</view>
              <view v-if="detailAttachments.length === 0" class="sec-empty">无附件</view>
              <view v-for="(a, ai) in detailAttachments" :key="`a${ai}`" class="sec-row">
                {{ textOf(a, ['name', 'id'], '附件') }}
              </view>
            </view>
            <view class="detail-flow-records">
              <view class="sec-title">流转记录 ({{ detailRecords.length }})</view>
              <view v-if="detailRecords.length === 0" class="sec-empty">无流转记录</view>
              <view v-for="(r, ri) in detailRecords" :key="`r${ri}`" class="sec-row">
                {{ textOf(r, ['title', 'id'], '记录') }}
                <text class="sec-time">{{ textOf(r, ['createTime']) }}</text>
              </view>
              <view class="sec-title">工作日志 ({{ detailWorklogs.length }})</view>
              <view v-if="detailWorklogs.length === 0" class="sec-empty">无工作日志</view>
              <view v-for="(w, wi) in detailWorklogs" :key="`w${wi}`" class="sec-row">
                {{ textOf(w, ['activityName', 'title', 'id'], '日志') }}
                <text class="sec-time">{{ textOf(w, ['createTime']) }}</text>
              </view>
            </view>
            <view v-if="detailTarget && active === 'pending'" class="detail-actions">
              <view class="detail-action detail-action-reject" role="button" tabindex="0" aria-label="驳回审批" :class="{ disabled: busy }" @tap="actDetail('reject')" @keydown.enter="actDetail('reject')" @keydown.space.prevent="actDetail('reject')">✕ 驳回</view>
              <view class="detail-action detail-action-approve" role="button" tabindex="0" aria-label="通过审批" :class="{ disabled: busy }" @tap="actDetail('approve')" @keydown.enter="actDetail('approve')" @keydown.space.prevent="actDetail('approve')">✓ 通过</view>
            </view>
          </scroll-view>
        </view>
      </view>
      <view class="fab" role="button" tabindex="0" aria-label="发起流程" @tap="goStart" @keydown.enter="goStart" @keydown.space.prevent="goStart">
        <text class="fab-plus">＋</text>
        <text class="fab-label">发起流程</text>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page {
  min-height: 100vh;
  background: var(--color-bg-page);
}
.tabs {
  display: flex;
  background: var(--color-surface);
}
.tab {
  flex: 1;
  text-align: center;
  padding: 24rpx 0;
  font-size: 30rpx;
  color: var(--color-text-secondary);
}
.tab.on {
  color: var(--color-primary);
  font-weight: 700;
  border-bottom: 4rpx solid var(--color-primary);
}
.tip {
  padding: 120rpx 0;
  text-align: center;
  color: var(--color-text-secondary);
  font-size: 28rpx;
}
.tip-error {
  color: var(--color-error);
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
.footer-error {
  color: var(--color-error);
}
.error-banner {
  padding: 20rpx 24rpx;
  background: var(--color-error-tint);
  border-radius: 12rpx;
  margin-top: 16rpx;
}
.load-more {
  color: var(--color-primary);
}
.list {
  background: var(--color-surface);
}
.item {
  padding: 28rpx 32rpx;
  border-bottom: 1px solid var(--color-divider);
}
.task-title { font-weight: 600; }
.task-id { display: block; margin-top: 6rpx; font-size: 22rpx; color: var(--color-text-muted); }
.title {
  font-size: 30rpx;
  font-weight: 600;
  color: var(--color-text-primary);
}
.meta {
  margin-top: 8rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.actions {
  margin-top: 16rpx;
  display: flex;
  gap: 16rpx;
  justify-content: flex-end;
}
/* TOUCH-1：审批原生动作按钮满足 44×44px 最小触控目标。 */
.actions button {
  min-height: 44px;
  min-width: 44px;
  line-height: 44px;
  padding: 0 24rpx;
  margin: 0;
}
.footer {
  padding: 24rpx;
  text-align: center;
  color: var(--color-text-secondary);
  font-size: 24rpx;
}
.fab {
  position: fixed;
  right: 32rpx;
  /* R293：全面屏安全区，避免浮动按钮被 Home Indicator 遮挡。 */
  bottom: calc(64rpx + constant(safe-area-inset-bottom));
  bottom: calc(64rpx + env(safe-area-inset-bottom));
  display: flex;
  align-items: center;
  gap: 8rpx;
  background: var(--color-primary);
  color: var(--color-surface);
  padding: 18rpx 28rpx;
  border-radius: 44rpx;
  box-shadow: 0 8rpx 24rpx rgba(45, 140, 240, 0.4);
}
.fab-plus {
  font-size: 36rpx;
  line-height: 1;
}
.fab-label {
  font-size: 26rpx;
}
.mask {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.45);
  z-index: 100;
  display: flex;
  align-items: flex-end;
}
.sheet {
  width: 100%;
  max-height: 76vh;
  background: var(--color-surface);
  border-radius: 24rpx 24rpx 0 0;
  display: flex;
  flex-direction: column;
  /* R293：全面屏底部安全区，避免内容被 Home Indicator 遮挡。 */
  padding-bottom: constant(safe-area-inset-bottom);
  padding-bottom: env(safe-area-inset-bottom);
}
.sheet-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 28rpx 32rpx;
  border-bottom: 1px solid var(--color-divider);
}
.sheet-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.sheet-close {
  font-size: 32rpx;
  color: var(--color-text-secondary);
}
.sheet-body {
  padding: 16rpx 32rpx 40rpx;
}
.detail-summary {
  padding: 20rpx 0 12rpx;
  border-bottom: 1px solid var(--color-divider);
}
.detail-summary-title {
  display: block;
  font-size: 32rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.detail-summary-meta {
  display: block;
  margin-top: 8rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.detail-summary-empty {
  margin-top: 8rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.detail-actions {
  display: flex;
  gap: 16rpx;
  padding: 12rpx 32rpx 20rpx;
  border-top: 1px solid var(--color-divider);
}
.detail-action {
  flex: 1;
  display: flex;
  align-items: center;
  justify-content: center;
  /* R11：拇指优先，详情动作大按钮满足 44×44px 最小触控目标。 */
  min-height: 44px;
  min-width: 44px;
  border-radius: 12rpx;
  font-size: 28rpx;
  font-weight: 700;
  color: var(--color-surface);
  background: var(--color-text-secondary);
}
.detail-action-approve {
  color: var(--color-surface);
  background: var(--color-primary);
}
.detail-action.disabled {
  opacity: 0.5;
}
.sec-title {
  margin-top: 20rpx;
  font-size: 26rpx;
  font-weight: 700;
  color: var(--color-primary);
}
.sec-empty {
  padding: 12rpx 0;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.sec-row {
  display: flex;
  justify-content: space-between;
  gap: 16rpx;
  padding: 14rpx 0;
  font-size: 26rpx;
  color: var(--color-text-secondary);
  border-bottom: 1px solid var(--color-divider);
}
.sec-time {
  color: var(--color-text-secondary);
  font-size: 22rpx;
}
/* R293：首屏加载用骨架屏替代文字提示。 */
.skeleton {
  padding: 24rpx 32rpx;
  display: flex;
  flex-direction: column;
  gap: 20rpx;
}
.skeleton-compact {
  padding: 12rpx 32rpx 24rpx;
}
.skeleton-row {
  height: 96rpx;
}
</style>
