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

const filtered = computed(() => {
  const q = keyword.value.trim().toLowerCase()
  if (!q) return rows.value
  return rows.value.filter((r) => {
    const title = String(r.title ?? r.name ?? '')
    const id = String(r.id ?? '')
    return title.toLowerCase().includes(q) || id.includes(q)
  })
})

function idOf(row: Row): string {
  return String(row.id ?? '')
}
function titleOf(row: Row): string {
  return String(row.title ?? row.name ?? '未命名文档')
}

async function load() {
  loading.value = true
  error.value = ''
  try {
    const payload = await contentCenter.listForReview()
    // 后端返回 ActionEnvelope（{ success, data, ... }），旧代码按裸数组解包导致列表恒空；
    // 同时保留裸数组分支，服务层以后若直接返回数组也不会崩。
    const rowsRaw = Array.isArray(payload) ? payload : Array.isArray(payload?.data) ? payload.data : []
    rows.value = rowsRaw as Row[]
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
  selected.value = row
  rejectReason.value = ''
  actionError.value = ''
}

function closeDetail() {
  selected.value = null
  rejectReason.value = ''
  actionError.value = ''
}

async function approve(row: Row) {
  const id = idOf(row)
  if (!id || busy.value) return
  const confirmed = await new Promise<boolean>((resolve) => {
    uni.showModal({
      title: '通过确认',
      content: '确认通过文档「' + titleOf(row) + '」？',
      success: (r) => resolve(!!r.confirm),
      fail: () => resolve(false),
    })
  })
  if (!confirmed) return
  busy.value = true
  error.value = ''
  try {
    await contentCenter.approve(id)
    uni.showToast({ title: '已通过', icon: 'success' })
    closeDetail()
    await load()
  } catch (e) {
    actionError.value = e instanceof Error ? e.message : '通过失败'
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
  const confirmed = await new Promise<boolean>((resolve) => {
    uni.showModal({
      title: '退回确认',
      content: '确认退回文档「' + titleOf(row) + '」？',
      success: (r) => resolve(!!r.confirm),
      fail: () => resolve(false),
    })
  })
  if (!confirmed) return
  busy.value = true
  error.value = ''
  try {
    await contentCenter.reject(id, reason)
    uni.showToast({ title: '已退回', icon: 'success' })
    closeDetail()
    await load()
  } catch (e) {
    actionError.value = e instanceof Error ? e.message : '退回失败'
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
    <text v-if="error" class="o2-error-banner">{{ error }}</text>
    <view v-if="loading" class="ai-skeleton-list" aria-label="加载中">
      <view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view><view class="ai-skeleton-line"></view>
    </view>
    <view v-else-if="error" class="o2-empty-guide">
      <text>待审列表加载失败</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载待审列表" @tap="load" @keydown.enter="load" @keydown.space.prevent="load">重试</view>
    </view>
    <view v-else-if="!rows.length" class="o2-empty-guide">
      <text>暂无待审文档</text>
      <text class="o2-empty-hint">来源：内容中心待审列表</text>
    </view>
    <view v-else-if="!filtered.length" class="o2-empty-guide">
      <text>没有匹配的文档</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="清除搜索" @tap="keyword = ''" @keydown.enter="keyword = ''" @keydown.space.prevent="keyword = ''">清除搜索</view>
    </view>
    <view v-else class="o2-list" role="region" aria-label="待审文档列表">
      <view v-for="(r, i) in filtered" :key="idOf(r) || i" class="o2-list-row is-actionable" role="button" tabindex="0" :aria-label="'查看' + titleOf(r) + '详情'" @tap="openDetail(r)" @keydown.enter="openDetail(r)" @keydown.space.prevent="openDetail(r)">
        <view class="o2-row-main">
          <text class="o2-row-title">{{ titleOf(r) }}</text>
          <text class="o2-status-tag is-warn">待审</text>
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
        <view class="o2-kv-row"><text class="k">栏目</text><text class="v">{{ String(selected.channelName ?? selected.categoryName ?? '—') }}</text></view>
        <view class="o2-kv-row"><text class="k">状态</text><text class="v">{{ statusLabel(selected.status ?? selected.taskStatus) || '—' }}</text></view>
        <view class="o2-kv-row"><text class="k">更新时间</text><text class="v">{{ formatDateTime(String(selected.updateTime ?? selected.createTime ?? '')) || '—' }}</text></view>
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
