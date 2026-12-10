<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { messageApi, type MessageRow } from '@/services'
import { useSession } from '@/store/session'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { parseServerDate } from '@/utils/datetime'
import { describeLoadError } from '@/utils/loadList'
import { feedback } from '@/ux/actionFeedback'

const session = useSession()
const rows = ref<MessageRow[]>([])
const loading = ref(false)
const loaded = ref(false)
const loadError = ref('')
// -1 = 服务端未读数不可用（未知）；0 = 明确无未读；>0 = 未读总数。
const unreadTotal = ref(-1)
const expandedRow = ref<MessageRow | null>(null)
const markingId = ref('')
const markError = ref('')
const readIds = ref<Set<string>>(new Set())
let loadSeq = 0

function idOf(row: MessageRow): string {
  const id = row.id
  return typeof id === 'string' ? id : id === undefined || id === null ? '' : String(id)
}

/** 消息标题/正文可能夹带手机号或邮箱：展示前统一打码。 */
function maskPii(value: unknown): string {
  const text = typeof value === 'string' ? value : value === undefined || value === null ? '' : String(value)
  return text
    .replace(/\b(1[3-9]\d)\d{4}(\d{4})\b/g, '$1****$2')
    .replace(/([A-Za-z0-9._%+-])[A-Za-z0-9._%+-]*(@[A-Za-z0-9.-]+\.[A-Za-z]{2,})/g, '$1***$2')
}

/** 标题兜底链：title → subject → content 片段 → id。 */
function titleOf(row: MessageRow): string {
  const candidate = row.title ?? row.subject ?? row.content ?? row.id
  const text = maskPii(candidate).trim()
  if (!text) return '未命名消息'
  return text.length > 40 ? text.slice(0, 40) + '…' : text
}

function timeOf(row: MessageRow): string {
  const raw = row.createTime
  const date = parseServerDate(raw)
  if (!date) return typeof raw === 'string' && raw ? raw : '时间未知'
  const pad = (n: number) => (n < 10 ? '0' + n : String(n))
  return (
    date.getFullYear() + '-' + pad(date.getMonth() + 1) + '-' + pad(date.getDate()) +
    ' ' + pad(date.getHours()) + ':' + pad(date.getMinutes())
  )
}

/** 列表接口不返回逐条已读状态：行上有真实字段就用它，否则按本次操作记录。 */
function serverReadState(row: MessageRow): string {
  for (const key of ['consumed', 'read', 'xconsumed']) {
    const value = row[key]
    if (value === true) return 'read'
    if (value === false) return 'unread'
  }
  return ''
}

function isUnread(row: MessageRow): boolean {
  const state = serverReadState(row)
  if (state) return state === 'unread'
  if (unreadTotal.value === 0) return false
  return !readIds.value.has(idOf(row))
}

const unreadText = computed(() => {
  if (unreadTotal.value < 0) return loading.value ? '未读数加载中…' : '未读数暂不可用'
  if (unreadTotal.value === 0) return '暂无未读消息'
  return '未读 ' + unreadTotal.value + ' 条'
})

async function load(): Promise<void> {
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  markError.value = ''
  try {
    const listResp = await messageApi.listMine(20)
    if (seq !== loadSeq) return
    rows.value = (Array.isArray(listResp?.data) ? listResp.data : []) as MessageRow[]
    const consume = session.user?.unique
    if (!consume) {
      unreadTotal.value = -1
      return
    }
    try {
      const countResp = await messageApi.unreadCount(consume)
      if (seq !== loadSeq) return
      const count = countResp?.data?.count
      unreadTotal.value = typeof count === 'number' && count >= 0 ? count : -1
    } catch {
      // 未读数只是增强：计数端点失败不影响消息列表，状态栏明确显示「暂不可用」。
      if (seq === loadSeq) unreadTotal.value = -1
    }
  } catch (e: unknown) {
    if (seq !== loadSeq) return
    loadError.value = describeLoadError('加载消息失败', e)
  } finally {
    if (seq === loadSeq) {
      loading.value = false
      loaded.value = true
    }
  }
}

async function markRead(row: MessageRow): Promise<void> {
  const id = idOf(row)
  if (!id || markingId.value) return
  markingId.value = id
  markError.value = ''
  try {
    await messageApi.markRead(id)
    readIds.value = new Set([...readIds.value, id])
    feedback.success('已标记为已读')
    // 服务器权威态：写成功后重拉列表与未读数。
    await load()
  } catch (e: unknown) {
    markError.value = describeLoadError('标记已读失败', e)
  } finally {
    markingId.value = ''
  }
}

function openRow(row: MessageRow): void {
  expandedRow.value = expandedRow.value === row ? null : row
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  await load()
})
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">消息</view>
      <view class="o2-title">消息中心</view>
      <view class="o2-subtitle">当前登录人的近期消息与未读提醒</view>
    </view>

    <view class="unread-bar" role="status" aria-live="polite">
      <text class="unread-count">{{ unreadText }}</text>
      <text class="unread-note">未读数由服务端统计；消息列表接口不返回逐条已读状态，行内已读标记以本次操作记录为准。</text>
    </view>

    <view v-if="markError" class="o2-error-banner" role="alert">
      <text class="o2-error-text">{{ markError }}</text>
    </view>

    <view v-if="loading" class="ai-skeleton-list" aria-hidden="true">
      <view class="ai-skeleton-line" />
      <view class="ai-skeleton-line" />
      <view class="ai-skeleton-line short" />
    </view>

    <view v-else-if="rows.length === 0 && loadError" class="o2-error-banner">
      <text class="o2-error-text">{{ loadError }}</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载消息" @tap="load" @keydown.enter.prevent="load" @keydown.space.prevent="load">重试</view>
    </view>

    <view v-else-if="loaded && rows.length === 0" class="o2-empty-guide">
      <text class="o2-empty-text">暂无消息</text>
      <text class="o2-empty-hint">新的站内消息会出现在这里。</text>
    </view>

    <view v-else class="message-list">
      <view
        v-for="row in rows"
        :key="idOf(row)"
        class="o2-list-row is-actionable"
        role="button"
        tabindex="0"
        :aria-label="'查看消息 ' + titleOf(row)"
        @tap="openRow(row)"
        @keydown.enter.prevent="openRow(row)"
        @keydown.space.prevent="openRow(row)"
      >
        <view class="o2-row-main">
          <text class="o2-row-title">{{ titleOf(row) }}</text>
          <text class="o2-status-tag" :class="isUnread(row) ? 'is-warn' : 'is-success'">{{ isUnread(row) ? '未读' : '已读' }}</text>
        </view>
        <text class="o2-row-meta">{{ timeOf(row) }}</text>

        <view v-if="expandedRow === row" class="card-expand" aria-label="消息详情">
          <view class="o2-kv-row"><text class="k">时间</text><text class="v">{{ timeOf(row) }}</text></view>
          <view class="o2-kv-row"><text class="k">发送方</text><text class="v">{{ maskPii(row.sender) || '未知发送方' }}</text></view>
          <view class="o2-kv-row"><text class="k">正文</text><text class="v">{{ maskPii(row.content) || '（无正文）' }}</text></view>
        </view>

        <view v-if="isUnread(row)" class="o2-row-actions">
          <view
            class="o2-cta-btn is-ghost"
            role="button"
            tabindex="0"
            aria-label="标记已读"
            @tap.stop="markRead(row)"
            @keydown.enter.stop.prevent="markRead(row)"
            @keydown.space.stop.prevent="markRead(row)"
          >{{ markingId === idOf(row) ? '标记中…' : '标记已读' }}</view>
        </view>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 32rpx;
  box-sizing: border-box;
}
.unread-bar {
  display: flex;
  flex-direction: column;
  gap: 8rpx;
  padding: 24rpx 28rpx;
  margin-bottom: 24rpx;
  border-radius: var(--radius-lg);
  background: var(--color-surface);
  border: 1rpx solid var(--hairline);
}
.unread-count {
  font-size: 30rpx;
  font-weight: 600;
  color: var(--color-text-primary);
}
.unread-note {
  font-size: 22rpx;
  line-height: 1.5;
  color: var(--color-text-secondary);
}
.message-list {
  display: flex;
  flex-direction: column;
  gap: 20rpx;
}
.card-expand {
  display: flex;
  flex-direction: column;
  gap: 4rpx;
  padding-top: 12rpx;
  border-top: 1rpx solid var(--hairline);
}
</style>
