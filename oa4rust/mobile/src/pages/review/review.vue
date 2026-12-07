<-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 内容审核：与桌面端 ContentReviewView 同口径，列表取待审文档，
 * 通过/退回调用真实文档发布端点，不做本地状态伪造。
 */
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { contentCenter } from '@/services'
import { ensureAuthenticated } from '@/utils/auth-guard'

type Row = Record<string, unknown>

const rows = ref<Row[]>([])
const selected = ref<Row | null>(null)
const keyword = ref('')
const rejectReason = ref('')
const loading = ref(false)
const error = ref('')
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
    const result = await contentCenter.listForReview()
    rows.value = Array.isArray(result) ? (result as Row[]) : []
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
}

function closeDetail() {
  selected.value = null
  rejectReason.value = ''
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
    error.value = e instanceof Error ? e.message : '通过失败'
  } finally {
    busy.value = false
  }
}

async function reject(row: Row) {
  const id = idOf(row)
  if (!id || busy.value) return
  const reason = rejectReason.value.trim()
  if (!reason) {
    error.value = '退回意见必填'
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
    await contentCenter.reject(id)
    uni.showToast({ title: '已退回', icon: 'success' })
    closeDetail()
    await load()
  } catch (e) {
    error.value = e instanceof Error ? e.message : '退回失败'
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="title">内容审核</view>
    <view class="search-box">
      <input v-model="keyword" class="search-input" type="text" placeholder="搜索文档标题 / ID" aria-label="搜索待审文档" />
    </view>
    <text v-if="error" class="tip-error">{{ error }}</text>
    <view v-if="loading" class="tip">加载中…</view>
    <view v-else-if="error" class="tip">
      <text>加载失败，请重试</text>
      <view class="retry" role="button" tabindex="0" aria-label="重试加载待审列表" @tap="load" @keydown.enter="load" @keydown.space.prevent="load">重试</view>
    </view>
    <view v-else-if="!rows.length" class="tip">暂无待审文档</view>
    <view v-else-if="!filtered.length" class="tip">没有匹配的文档</view>
    <view v-else class="list" role="region" aria-label="待审文档列表">
      <view v-for="(r, i) in filtered" :key="idOf(r) || i" class="card" role="button" tabindex="0" :aria-label="'查看' + titleOf(r) + '详情'" @tap="openDetail(r)" @keydown.enter="openDetail(r)" @keydown.space.prevent="openDetail(r)">
        <text class="card-title">{{ titleOf(r) }}</text>
        <text class="card-meta">ID：{{ idOf(r) }}</text>
      </view>
    </view>

    <view v-if="selected" class="detail" role="region" aria-label="审核详情">
      <view class="detail-head">
        <text class="detail-title">{{ titleOf(selected) }}</text>
        <text class="detail-close" role="button" tabindex="0" aria-label="关闭审核详情" @tap="closeDetail" @keydown.enter="closeDetail" @keydown.space.prevent="closeDetail">关闭</text>
      </view>
      <text class="detail-body">{{ JSON.stringify(selected, null, 2) }}</text>
      <input v-model="rejectReason" class="reason-input" type="text" placeholder="退回意见（退回时必填）" aria-label="退回意见" />
      <button class="action approve" :disabled="busy" @tap="approve(selected)">通过</button>
      <button class="action reject" :disabled="busy" @tap="reject(selected)">退回</button>
    </view>
  </view>
</template>

<style scoped>
.page { min-height: 100vh; padding: 32rpx; box-sizing: border-box; background: var(--color-bg-page); }
.title { font-size: 36rpx; font-weight: 700; color: var(--color-text-primary); margin-bottom: 24rpx; }
.search-box { margin-bottom: 24rpx; }
.search-input { min-height: 88rpx; border: 1rpx solid var(--color-border); border-radius: 16rpx; padding: 16rpx 24rpx; font-size: 28rpx; background: var(--color-surface); color: var(--color-text-primary); }
.tip { padding: 48rpx 0; text-align: center; font-size: 28rpx; color: var(--color-text-secondary); }
.tip-error { display: block; font-size: 26rpx; color: var(--color-error); margin-bottom: 12rpx; }
.retry { display: inline-flex; align-items: center; justify-content: center; min-height: 88rpx; min-width: 176rpx; margin-top: 16rpx; border-radius: 16rpx; border: 1rpx solid var(--color-primary); color: var(--color-primary); font-size: 28rpx; }
.list { display: flex; flex-direction: column; gap: 16rpx; }
.card { display: flex; flex-direction: column; gap: 8rpx; padding: 24rpx; border-radius: 16rpx; background: var(--color-surface); min-height: 112rpx; }
.card-title { font-size: 30rpx; color: var(--color-text-primary); }
.card-meta { font-size: 24rpx; color: var(--color-text-secondary); }
.detail { margin-top: 32rpx; padding: 24rpx; border-radius: 16rpx; background: var(--color-surface); }
.detail-head { display: flex; justify-content: space-between; align-items: center; }
.detail-title { font-size: 32rpx; font-weight: 700; }
.detail-close { min-height: 88rpx; line-height: 88rpx; min-width: 88rpx; text-align: right; font-size: 26rpx; color: var(--color-primary); }
.detail-body { display: block; font-size: 24rpx; color: var(--color-text-secondary); white-space: pre-wrap; word-break: break-all; max-height: 400rpx; overflow-y: auto; }
.reason-input { min-height: 88rpx; border: 1rpx solid var(--color-border); border-radius: 16rpx; padding: 16rpx 24rpx; font-size: 28rpx; margin-top: 16rpx; }
.action { min-height: 88rpx; line-height: 88rpx; font-size: 28rpx; border-radius: 16rpx; margin-top: 16rpx; }
.action.approve { background: var(--color-primary); color: var(--color-surface); }
.action.reject { background: var(--color-surface); color: var(--color-error); border: 1rpx solid var(--color-error-tint); }
</style>
