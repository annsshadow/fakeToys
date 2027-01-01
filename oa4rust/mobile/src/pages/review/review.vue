<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 内容审核：与桌面端 ContentReviewView 同口径，列表取待审文档，
 * 通过/退回调用真实文档发布端点，不做本地状态伪造。
 */
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { contentCenter } from '@/services'
import { statusLabel } from '@/services/statusLabels'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { formatDateTime } from '@/utils/datetime'

type Row = Record<string, unknown>

const rows = ref<Row[]>([])
const selected = ref<Row | null>(null)
const keyword = ref('')
const rejectReason = ref('')
const loading = ref(false)
const error = ref('')
// 动作失败与列表加载失败分开：通过/退回失败不得把列表替换成「待审列表加载失败」。
const actionError = ref('')
const busy = ref(false)
// #652：每次打开/关闭详情递增序号，旧写请求的反馈只能归属原详情上下文。
const detailToken = ref(0)
// #641：按服务端分页拉全量，避免首屏 50 条限制状态计数与搜索。
const pageSize = ref(50)
const serverTotal = ref<number | null>(null)

const REVIEW_FILTERS = [
  { key: 'draft', label: '待审' },
  { key: 'pending', label: '审核中' },
  { key: 'published', label: '已发布' },
  { key: 'canceled', label: '已退回' },
  { key: 'all', label: '全部' },
] as const
type ReviewFilter = (typeof REVIEW_FILTERS)[number]['key']
// 与桌面 ContentReviewView 一致：默认停在「待审」，不把已发布/已退回文档当待审。
const statusFilter = ref<ReviewFilter>('draft')
const filterLabel = computed(() => REVIEW_FILTERS.find((f) => f.key === statusFilter.value)?.label ?? '待审')

/** 行状态统一小写；后端未给状态时为空串（桌面端同样按「待审」处理）。 */
function statusOf(row: Row): string {
  const raw = row.status ?? row.taskStatus
  return typeof raw === 'string' ? raw.trim().toLowerCase() : ''
}

/** 与桌面 ContentReviewView.vue:24-29 同口径：待审 = draft 或空状态；其余精确匹配；all 不过滤。 */
function reviewMatches(status: string, filter: ReviewFilter): boolean {
  if (filter === 'all') return true
  if (filter === 'draft') return status === 'draft' || status === ''
  return status === filter
}

function matchesFilter(row: Row): boolean {
  return reviewMatches(statusOf(row), statusFilter.value)
}

/** 计数与列表用同一个谓词，切换筛选或刷新列表后两者天然同步。 */
function countOf(key: ReviewFilter): number {
  if (key === 'all') return serverTotal.value ?? rows.value.length
  return rows.value.filter((row) => reviewMatches(statusOf(row), key)).length
}

const statusRows = computed(() => rows.value.filter((row) => matchesFilter(row)))

const filtered = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  if (!q) return statusRows.value
  return statusRows.value.filter((r) => {
    const title = String(r.title ?? r.name ?? '')
    const id = String(r.id ?? '')
    return title.toLowerCase().includes(q) || id.includes(q)
  })
})

/** 空态文案随筛选变化：搜索无命中优先说明搜索，否则说明当前筛选为空。 */
function emptyTextFor(keywordText: string, label: string): string {
  return keywordText.trim() ? '没有匹配的文档' : `「${label}」筛选下暂无文档`
}
const emptyFilterText = computed(() => emptyTextFor(keyword.value, filterLabel.value))

function switchFilter(key: ReviewFilter): void {
  statusFilter.value = key
}

function idOf(row: Row): string {
  return String(row.id ?? '')
}
function titleOf(row: Row): string {
  const raw = row.title ?? row.name
  const text = typeof raw === 'string' ? raw.trim() : ''
  return text || '未命名文档'
}

/** 状态标签显示服务端真实状态（单一映射），空状态按筛选口径视为待审。 */
function statusTextOf(row: Row): string {
  const status = statusOf(row)
  return statusLabel(status) || '待审'
}

function tagClassOf(row: Row): string {
  const status = statusOf(row)
  if (status === 'published') return 'is-success'
  if (status === 'canceled' || status === 'rejected') return 'is-danger'
  return 'is-warn'
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    // #641：按服务端 count 续页拉全量；分状态计数与标题/ID 搜索因此不被首屏大小截断。
    const collected: Row[] = []
    let total = 0
    let p = 1
    do {
      const payload = await contentCenter.listForReview({ page: p, size: pageSize.value })
      const envelope = payload as { data?: unknown; count?: number }
      const rowsRaw = Array.isArray(payload) ? payload : Array.isArray(envelope?.data) ? envelope.data : []
      const fetched = rowsRaw as Row[]
      collected.push(...fetched)
      total = Number(envelope?.count ?? collected.length)
      p += 1
    } while (collected.length < total && p <= 100)
    rows.value = collected
    serverTotal.value = total
  } catch (e) {
    error.value = e instanceof Error ? e.message : '待审列表加载失败'
  } finally {
    loading.value = false
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  void load()
})

function openDetail(row: Row) {
  detailToken.value += 1
  selected.value = row
  rejectReason.value = ''
  actionError.value = ''
}

function closeDetail() {
  detailToken.value += 1
  selected.value = null
  rejectReason.value = ''
  actionError.value = ''
}

async function approve(row: Row) {
  const id = idOf(row)
  if (!id || busy.value) return
  const token = detailToken.value
  // 弹窗阶段就占住守卫：否则确认框打开期间再点一次会叠出第二个弹窗与两次写请求。
  busy.value = true
  try {
    const confirmed = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title: '通过确认',
        content: '确认通过文档「' + titleOf(row) + '」？',
        success: (r) => resolve(!!r.confirm),
        fail: () => resolve(false),
      })
    })
    if (!confirmed) return
    error.value = ''
    await contentCenter.approve(id)
    // 旧请求晚到不得关闭新详情或把错误写到新文档下方。
    if (token !== detailToken.value || selected.value?.id !== row.id) return
    uni.showToast({ title: '已通过', icon: 'success' })
    closeDetail()
    await load()
  } catch (e) {
    if (token === detailToken.value && selected.value?.id === row.id) {
      actionError.value = e instanceof Error ? e.message : '通过失败'
    }
  } finally {
    busy.value = false
  }
}
async function reject(row: Row) {
  const id = idOf(row)
  if (!id || busy.value) return
  const reason = rejectReason.value.trim()
  if (!reason) {
    actionError.value = '退回意见必填'
    return
  }
  const token = detailToken.value
  // 同 approve：确认框打开前即占住守卫，避免叠弹窗与重复退回。
  busy.value = true
  try {
    const confirmed = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title: '退回确认',
        content: '确认退回文档「' + titleOf(row) + '」？',
        success: (r) => resolve(!!r.confirm),
        fail: () => resolve(false),
      })
    })
    if (!confirmed) return
    error.value = ''
    await contentCenter.reject(id, reason)
    if (token !== detailToken.value || selected.value?.id !== row.id) return
    uni.showToast({ title: '已退回', icon: 'success' })
    closeDetail()
    await load()
  } catch (e) {
    if (token === detailToken.value && selected.value?.id === row.id) {
      actionError.value = e instanceof Error ? e.message : '退回失败'
    }
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">内容中心</view>
      <view class="o2-title">内容审核</view>
      <view class="o2-subtitle">待审文档 · 通过或退回均记录真实操作</view>
    </view>
    <view class="o2-searchbar">
      <input v-model="keyword" type="text" placeholder="搜索文档标题 / ID" aria-label="搜索待审文档" />
    </view>
    <view class="status-filter" role="region" aria-label="审核状态筛选">
      <view class="o2-tabs" role="tablist" aria-label="文档状态">
        <view
          v-for="f in REVIEW_FILTERS"
          :key="f.key"
          class="o2-tab"
          :class="{ 'is-active': statusFilter === f.key }"
          role="tab"
          :aria-selected="statusFilter === f.key"
          tabindex="0"
          :aria-label="f.label + ' ' + countOf(f.key) + ' 条'"
          @tap="switchFilter(f.key)"
          @keydown.enter="switchFilter(f.key)"
          @keydown.space.prevent="switchFilter(f.key)"
        >
          {{ f.label }} {{ countOf(f.key) }}
        </view>
      </view>
    </view>
    <text v-if="error" class="o2-error-banner">{{ error }}</text>
    <view v-if="loading" class="ai-skeleton-list" aria-label="加载中">
      <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
    </view>
    <view v-else-if="error" class="o2-empty-guide">
      <text>待审列表加载失败</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载待审列表" @tap="load" @keydown.enter="load" @keydown.space.prevent="load">重试</view>
    </view>
    <view v-else-if="!rows.length" class="o2-empty-guide">
      <block v-if="statusFilter === 'draft'">
        <text>暂无待审文档</text>
        <text class="o2-empty-hint">来源：内容中心待审列表</text>
      </block>
      <block v-else>
        <text>「{{ filterLabel }}」筛选下暂无文档</text>
        <text class="o2-empty-hint">当前筛选：{{ filterLabel }}</text>
      </block>
    </view>
    <view v-else-if="!filtered.length" class="o2-empty-guide">
      <text>{{ emptyFilterText }}</text>
      <view v-if="keyword.trim()" class="o2-retry" role="button" tabindex="0" aria-label="清除搜索" @tap="keyword = ''" @keydown.enter="keyword = ''" @keydown.space.prevent="keyword = ''">清除搜索</view>
      <text v-else class="o2-empty-hint">切换上方状态筛选查看其它文档</text>
    </view>
    <view v-else class="o2-list" role="region" aria-label="待审文档列表">
      <view v-for="(r, i) in filtered" :key="idOf(r) || i" class="o2-list-row is-actionable" role="button" tabindex="0" :aria-label="'查看' + titleOf(r) + '详情'" @tap="openDetail(r)" @keydown.enter="openDetail(r)" @keydown.space.prevent="openDetail(r)">
        <view class="o2-row-main">
          <text class="o2-row-title">{{ titleOf(r) }}</text>
          <text class="o2-status-tag" :class="tagClassOf(r)">{{ statusTextOf(r) }}</text>
        </view>
        <text class="o2-row-meta">ID：{{ idOf(r) || '—' }}</text>
      </view>
    </view>

    <view v-if="selected" class="o2-detail-sheet" role="region" aria-label="审核详情">
      <view class="o2-detail-head">
        <text class="o2-detail-title">{{ titleOf(selected) }}</text>
        <text class="detail-close" role="button" tabindex="0" aria-label="关闭审核详情" @tap="closeDetail" @keydown.enter="closeDetail" @keydown.space.prevent="closeDetail">关闭</text>
      </view>
      <text v-if="actionError" class="o2-error-banner">{{ actionError }}</text>
      <view class="o2-kv" aria-label="文档真实字段">
        <view class="o2-kv-row"><text class="k">文档 ID</text><text class="v">{{ idOf(selected) || '—' }}</text></view>
        <view class="o2-kv-row"><text class="k">标题</text><text class="v">{{ String(selected.title ?? selected.name ?? '—') }}</text></view>
        <view class="o2-kv-row"><text class="k">作者</text><text class="v">{{ String(selected.author ?? selected.creatorPerson ?? selected.creator ?? '—') }}</text></view>
        <view class="o2-kv-row"><text class="k">栏目</text><text class="v">{{ String(selected.category_name ?? selected.categoryName ?? selected.channelName ?? selected.category_title ?? '—') }}</text></view>
        <view class="o2-kv-row"><text class="k">状态</text><text class="v">{{ statusLabel(selected.status ?? selected.taskStatus) || '—' }}</text></view>
        <view class="o2-kv-row"><text class="k">创建时间</text><text class="v">{{ formatDateTime(String(selected.create_time ?? selected.createTime ?? '')) || '—' }}</text></view>
        <view v-if="selected.update_time || selected.updateTime" class="o2-kv-row"><text class="k">更新时间</text><text class="v">{{ formatDateTime(String(selected.update_time ?? selected.updateTime)) || '—' }}</text></view>
      </view>
      <view class="o2-form-field">
        <text class="field-label">退回意见（退回时必填）</text>
        <input v-model="rejectReason" type="text" placeholder="填写退回意见" aria-label="退回意见" />
      </view>
      <view class="o2-action-bar">
        <button class="o2-cta-btn" :disabled="busy" @tap="approve(selected)">通过</button>
        <button class="o2-cta-btn is-danger" :disabled="busy" @tap="reject(selected)">退回</button>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page { min-height: 100vh; padding: var(--space-page-gutter); box-sizing: border-box; background: var(--color-bg-page); }
.o2-list { display: flex; flex-direction: column; gap: var(--space-3); }
.detail-close {
  min-height: var(--touch-target-min);
  display: inline-flex;
  align-items: center;
  padding: 0 var(--space-3);
  font-size: var(--font-size-sm);
  color: var(--brand);
}
</style>
