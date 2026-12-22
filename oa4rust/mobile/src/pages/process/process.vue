<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { processApi } from '@/services'
import { statusLabel } from '@/services/statusLabels'
import { formatDateTime } from '@/utils/datetime'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { feedback, onceAction } from '@/ux/actionFeedback'
import { createLatestGate } from '@/utils/latest'
import { describeLoadError } from '@/utils/loadList'
import { describeProcessError, loadProcessPage, mergeProcessRows, type ProcessTab } from './processList'

type TabKey = 'pending' | 'done' | 'started' | 'read'
const tabs: { key: TabKey; label: string }[] = [
  { key: 'pending', label: '待办' },
  { key: 'done', label: '已办' },
  { key: 'started', label: '我发起' },
  { key: 'read', label: '抄送' },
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
// 申请人填写的表单数据（x_data）：审批人必须先看到内容再决定通过/驳回。
const detailData = ref<Record<string, unknown>>({})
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
  detailData.value = {}
  const settle = async <T>(p: Promise<{ data?: T[] }>, label: string): Promise<T[]> => {
    try {
      return (await p).data ?? []
    } catch (e) {
      // 单节失败置空不该静默：记下第一条错误，详情浮层顶部统一展示。
      if (!detailError.value && detailGate.isLatest(token)) detailError.value = describeLoadError(label, e)
      return []
    }
  }
  const [att, rec, log, data] = await Promise.all([
    settle(processApi.attachments(id), '附件加载失败'),
    settle(processApi.records(id), '流转记录加载失败'),
    settle(processApi.worklogs(id), '工作日志加载失败'),
    settle(processApi.workData(id), '表单数据加载失败'),
  ])
  if (!detailGate.isLatest(token)) return
  detailAttachments.value = att
  detailRecords.value = rec
  detailWorklogs.value = log
  // workData 成功时 data 是对象；失败时 settle 返回 []，按「无数据」处理而不是伪造字段。
  detailData.value = Array.isArray(data) ? {} : (data as Record<string, unknown>)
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
  detailData.value = {}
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
/** 原始键片段出现在标题任意位置都不可直接展示（start: / s3-process- / work-reject- / probe-w-）。 */
function hasRawKeyFragment(value: string): boolean {
  return /(?:start:|s3-process-|work-reject-|probe-w-)/i.test(value)
}
/** 应用名是后端可空字段：空串/空白统一收敛为占位文案，详情与列表不得混用「—」和空串。 */
function applicationNameOf(value: unknown): string {
  return typeof value === 'string' && value.trim() ? value.trim() : '未命名应用'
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
  const readable = candidates.find((v) => !isRawProcessKey(v) && !hasRawKeyFragment(v))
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
    if (typeof v !== 'string' || !v) continue
    // 状态是后端英文枚举，必须经单一映射中文化；应用名原样展示；时间统一到分钟精度（去微秒）。
    parts.push(k === 'taskStatus' || k === 'workStatus' ? statusLabel(v) : k === 'createTime' ? formatDateTime(v) : v)
  }
  return parts.join(' · ')
}

/** 概要只消费当前详情行的真实字段：状态/应用名称显式读取，不按 metaOf 位置拆分；无字段时显式空态不造假。 */
const detailSummary = computed(() => {
  const row = detailTarget.value?.row
  const status = row ? (row.taskStatus ?? row.workStatus) : undefined
  const statusText = typeof status === 'string' ? status : ''
  const rawApplicant = row && typeof row.applicationName === 'string' ? row.applicationName.trim() : ''
  return {
    status: statusLabel(statusText),
    applicant: applicationNameOf(rawApplicant),
    hasMeta: Boolean(statusText || rawApplicant),
  }
})

/** 人员 / 组织分区只读真实字段；后端没给就整节显式「—」，不拿附件冒充。 */
const personOrgRows = computed(() => {
  const row = detailTarget.value?.row ?? {}
  const fields: { label: string; keys: string[] }[] = [
    { label: '处理人', keys: ['person'] },
    { label: '发起人', keys: ['creatorPersonName'] },
    { label: '所属组织', keys: ['creatorUnitName'] },
  ]
  return fields
    .map((f) => ({ label: f.label, value: textOf(row, f.keys) }))
    .filter((f) => f.value)
})

/** 表单值可能是标量 / 数组 / 嵌套对象：统一转可读文本，键一个都不丢。 */
function displayValue(value: unknown): string {
  if (value === null || value === undefined) return '—'
  if (typeof value === 'string') return value.trim() || '（空）'
  if (typeof value === 'number' || typeof value === 'boolean') return String(value)
  try {
    return JSON.stringify(value)
  } catch {
    return String(value)
  }
}

/** 表单数据行（顺序同服务端 JSON 键顺序）。 */
const detailDataRows = computed(() =>
  Object.entries(detailData.value).map(([key, value]) => ({ key, text: displayValue(value) })),
)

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
      : tab === 'started'
        ? processApi.startedList(targetPage, size)
        : processApi.readList(targetPage, size)
}

async function loadFirst() {
  // 页签切得快时旧请求会晚到：只认最新一次，过期响应不写 rows/hasMore。
  const token = pageGate.begin()
  const targetTab = active.value
  loading.value = true
  loadError.value = ''
  try {
    // 抄送与三旧页签共用分页管线；ProcessTab（processList.ts，不在本任务 inScope）尚未含 read，
    // 这里只在类型边界收窄，运行值原样传给 fetchPage。
    const result = await loadProcessPage<Record<string, unknown>>(fetchPage, targetTab as ProcessTab, 1)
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
    const result = await loadProcessPage<Record<string, unknown>>(fetchPage, targetTab as ProcessTab, page.value + 1)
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

/** 审批动作：先收集处理意见（可留空），再走 /task/{id}/complete|reject。 */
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
  if (!onceAction(`process-${taskId}-${action}`)) {
    // 节流命中也要释放 busy，否则所有审批按钮会永久禁用（t1006）。
    busy.value = false
    return
  }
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

/**
 * 退回（当前办理人）：与桌面端 ApprovalTaskDetail 同一端点
 * PUT /work/v2/{workId}/rollback，body { reason }；后端有状态机守卫 + 归属门。
 * 原因必填，二次输入框即确认，busy 防重，失败回显服务端原文。
 */
function actRollback() {
  const row = detailTarget.value?.row
  const workId = row ? workIdOf(row) : ''
  if (!workId || busy.value) return
  busy.value = true
  uni.showModal({
    title: '退回到上一节点',
    content: '填写退回原因（必填）',
    placeholder: '退回原因',
    showInput: true,
    success: (r) => {
      if (!r.confirm) {
        busy.value = false
        return
      }
      const reason = r.content?.trim() || ''
      if (!reason) {
        feedback.error('请填写退回原因')
        busy.value = false
        return
      }
      void runRollback(workId, reason)
    },
    fail: () => {
      busy.value = false
    },
  })
}

async function runRollback(workId: string, reason: string) {
  if (!onceAction(`process-${workId}-rollback`)) {
    busy.value = false
    return
  }
  try {
    await processApi.rollbackTask(workId, reason)
    feedback.success('已退回上一节点')
    closeDetail()
    loadFirst()
  } catch (e) {
    // 服务端原文（如状态机拒绝）直接展示，不吞成通用文案。
    feedback.error(e instanceof Error ? e.message : '退回失败')
  } finally {
    busy.value = false
  }
}
</script>


<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">流程</view>
      <view class="o2-title">审批中心</view>
      <view class="o2-subtitle">待办 / 已办 / 我发起 / 抄送 · 数据来自流程服务</view>
    </view>

    <view class="process-section" role="region" aria-label="流程筛选">
      <view class="o2-tabs" role="tablist" aria-label="流程状态">
        <view v-for="t in tabs" :key="t.key" class="o2-tab" :class="{ 'is-active': active === t.key }" role="tab" :aria-selected="active === t.key" tabindex="0" :aria-label="t.label" @tap="switchTab(t.key)" @keydown.enter="switchTab(t.key)" @keydown.space.prevent="switchTab(t.key)">
          {{ t.label }}
        </view>
      </view>
    </view>

    <view class="process-section" role="region" aria-label="流程列表">
      <view v-if="loading && rows.length === 0" class="ai-skeleton-list" aria-hidden="true">
        <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
      </view>
      <view v-else-if="rows.length === 0 && loadError" class="o2-empty-guide">
        <text class="o2-error-banner">{{ loadError }}</text>
        <view class="o2-retry" role="button" tabindex="0" aria-label="重试" @tap="loadFirst" @keydown.enter="loadFirst" @keydown.space.prevent="loadFirst">重试</view>
      </view>
      <view v-else-if="rows.length === 0" class="o2-empty-guide">
        <text>暂无{{ tabs.find((t) => t.key === active)?.label }}</text>
        <text class="o2-empty-hint">来源：流程服务 · 无数据或请求失败时会明确区分</text>
      </view>
      <view v-else class="o2-list">
        <view v-for="(row, i) in rows" :key="i" class="o2-list-row" role="button" tabindex="0" :aria-label="titleOf(row, i)" @tap="openDetail(row, i)" @keydown.enter="openDetail(row, i)" @keydown.space.prevent="openDetail(row, i)">
          <view class="o2-row-main" data-testid="h5-process-title">
            <text class="o2-row-title">{{ titleOf(row, i) }}</text>
            <text v-if="row.taskStatus || row.workStatus" class="o2-status-tag">{{ statusLabel(row.taskStatus || row.workStatus) }}</text>
          </view>
          <text class="o2-row-meta">{{ metaOf(row) || '—' }}</text>
          <text v-if="taskIdOf(row)" class="o2-row-meta">流程号 {{ taskIdOf(row) }}</text>
          <view v-if="active === 'pending'" class="o2-inline-actions">
            <view class="o2-cta-btn is-danger" role="button" tabindex="0" :class="{ disabled: busy }" @tap.stop="act(row, 'reject')" @keydown.enter.stop="act(row, 'reject')">驳回</view>
            <view class="o2-cta-btn" role="button" tabindex="0" :class="{ disabled: busy }" @tap.stop="act(row, 'approve')" @keydown.enter.stop="act(row, 'approve')">通过</view>
          </view>
        </view>
      </view>
      <view v-if="rows.length > 0" class="o2-load-more">
        <view v-if="loadError" class="o2-error-banner">
          {{ loadError }}
          <view class="o2-retry" role="button" tabindex="0" aria-label="重试" @tap="loadMore" @keydown.enter="loadMore" @keydown.space.prevent="loadMore">重试</view>
        </view>
        <view v-else-if="loadingMore">加载更多…</view>
        <view v-else-if="hasMore" class="o2-retry" role="button" tabindex="0" aria-label="加载更多" @tap="loadMore" @keydown.enter="loadMore" @keydown.space.prevent="loadMore">加载更多</view>
        <view v-else>已加载 {{ rows.length }} 条</view>
      </view>
    </view>

    <view class="process-section" role="region" aria-label="流程详情">
      <view v-if="detailOpen" class="mask" role="button" tabindex="0" aria-label="关闭详情" @tap="closeDetail" @keydown.enter="closeDetail" @keydown.space.prevent="closeDetail">
        <view class="o2-detail-sheet" @tap.stop>
          <view class="o2-detail-head">
            <text class="o2-detail-title" data-testid="h5-process-detail-title">{{ detailTitle }}</text>
            <text class="detail-close" role="button" tabindex="0" aria-label="关闭详情" @tap="closeDetail" @keydown.enter="closeDetail" @keydown.space.prevent="closeDetail">✕</text>
          </view>
          <view v-if="detailLoading" class="ai-skeleton-list" aria-hidden="true">
            <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
          </view>
          <scroll-view v-else scroll-y class="sheet-body">
            <view v-if="detailError" class="o2-error-banner">
              {{ detailError }}
              <view class="o2-retry" role="button" tabindex="0" aria-label="重试" @tap="retryDetail" @keydown.enter="retryDetail" @keydown.space.prevent="retryDetail">重试</view>
            </view>
            <!-- 五段式：关键字段 / 人员组织 / 附件 / 时间 / 流程信息；缺字段显式「—」 -->
            <view class="o2-kv">
              <view class="o2-kv-row"><text class="k">状态</text><text class="v">{{ detailSummary.status || '—' }}</text></view>
              <view class="o2-kv-row"><text class="k">应用名称</text><text class="v">{{ detailSummary.applicant }}</text></view>
              <view v-if="!detailSummary.hasMeta" class="o2-empty-hint">暂无可展示的关键字段</view>
            </view>
            <view class="detail-sec">
              <view class="sec-title">人员 / 组织</view>
              <view v-if="personOrgRows.length === 0" class="sec-empty">—</view>
              <view v-for="po in personOrgRows" :key="po.label" class="o2-kv-row"><text class="k">{{ po.label }}</text><text class="v">{{ po.value }}</text></view>
            </view>
            <view class="detail-sec">
              <view class="sec-title">表单数据</view>
              <view v-if="detailDataRows.length === 0" class="sec-empty">无表单数据</view>
              <view v-for="d in detailDataRows" :key="d.key" class="o2-kv-row"><text class="k">{{ d.key }}</text><text class="v">{{ d.text }}</text></view>
            </view>
            <!-- 本节数据源是 processApi.attachments(workId)：标题必须写「附件」，不得标成人员 / 组织。 -->
            <view class="detail-sec">
              <view class="sec-title">附件</view>
              <view v-if="detailAttachments.length === 0" class="sec-empty">—</view>
              <view v-for="(a, ai) in detailAttachments" :key="`a${ai}`" class="sec-row">{{ textOf(a, ['name', 'id'], '附件') }}</view>
            </view>
            <view class="detail-sec">
              <view class="sec-title">时间</view>
              <view class="o2-kv-row"><text class="k">流程号</text><text class="v">{{ detailTarget ? taskIdOf(detailTarget.row) : '—' }}</text></view>
            </view>
            <view class="detail-sec">
              <view class="sec-title">流程信息</view>
              <view v-if="detailRecords.length === 0" class="sec-empty">无流转记录</view>
              <view v-for="(rc, ri) in detailRecords" :key="`r${ri}`" class="sec-row">
                {{ textOf(rc, ['title', 'id'], '记录') }}
                <text class="sec-time">{{ formatDateTime(textOf(rc, ['createTime'])) || '—' }}</text>
              </view>
              <view class="sec-title">工作日志</view>
              <view v-if="detailWorklogs.length === 0" class="sec-empty">无工作日志</view>
              <view v-for="(w, wi) in detailWorklogs" :key="`w${wi}`" class="sec-row">
                {{ textOf(w, ['activityName', 'title', 'id'], '日志') }}
                <text class="sec-time">{{ formatDateTime(textOf(w, ['createTime'])) || '—' }}</text>
              </view>
            </view>
            <view v-if="detailTarget && active === 'pending'" class="o2-action-bar">
              <view class="o2-cta-btn is-ghost" role="button" tabindex="0" :class="{ disabled: busy }" @tap.stop="actRollback" @keydown.enter.stop="actRollback" @keydown.space.prevent.stop="actRollback">退回</view>
              <view class="o2-cta-btn is-danger" role="button" tabindex="0" :class="{ disabled: busy }" @tap.stop="actDetail('reject')" @keydown.enter.stop="actDetail('reject')">驳回</view>
              <view class="o2-cta-btn" role="button" tabindex="0" :class="{ disabled: busy }" @tap.stop="actDetail('approve')" @keydown.enter.stop="actDetail('approve')">通过</view>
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
/* R14/R44：流程三项 IA 重做——共享列表行 / 胶囊审批 / 四段详情；交互与端点不变 */
.page { min-height: 100vh; padding: var(--space-page-gutter); box-sizing: border-box; background: var(--color-bg-page); }
.process-section { margin-bottom: var(--space-4); }
.o2-list { display: flex; flex-direction: column; gap: var(--space-3); }
.o2-inline-actions { display: flex; gap: var(--space-2); justify-content: flex-end; margin-top: var(--space-2); }
.o2-inline-actions .o2-cta-btn { min-height: var(--control-height-sm); }
.fab {
  position: fixed;
  right: var(--space-4);
  /* R293：全面屏安全区，浮动按钮不被 Home Indicator 遮挡 */
  bottom: calc(64rpx + constant(safe-area-inset-bottom));
  bottom: calc(64rpx + env(safe-area-inset-bottom));
  display: flex;
  align-items: center;
  gap: var(--space-1);
  background: var(--brand);
  color: var(--surface);
  padding: var(--space-2) var(--space-4);
  border-radius: var(--radius-full);
  box-shadow: var(--shadow-elev-2);
}
.fab-plus { font-size: var(--font-size-2xl); line-height: 1; }
.fab-label { font-size: var(--font-size-sm); }
.mask {
  position: fixed;
  inset: 0;
  background: var(--overlay);
  z-index: var(--z-modal);
  display: flex;
  align-items: flex-end;
}
.detail-close { min-height: var(--touch-target-min); display: inline-flex; align-items: center; padding: 0 var(--space-3); font-size: var(--font-size-sm); color: var(--ink-secondary); }
.sheet-body { padding: var(--space-3) var(--space-4) var(--space-6); }
.detail-sec { margin-top: var(--space-3); }
.sec-title { font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); color: var(--brand); margin-top: var(--space-3); }
.sec-empty { padding: var(--space-2) 0; font-size: var(--font-size-sm); color: var(--ink-tertiary); }
.sec-row { display: flex; justify-content: space-between; gap: var(--space-2); padding: var(--space-2) 0; font-size: var(--font-size-sm); color: var(--ink-secondary); border-bottom: 1px solid var(--hairline); }
.sec-time { color: var(--ink-tertiary); font-size: var(--font-size-xs); }
</style>
