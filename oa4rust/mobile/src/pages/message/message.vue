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
import { inboxCursorOf } from '@/utils/inboxCursor'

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
// 分页：此前只拉最近 20 条，更早的消息在移动端完全不可达。
const PAGE_SIZE = 20
const page = ref(1)
const hasMore = ref(false)
const loadingMore = ref(false)
// 失败来源：列表刷新失败与「加载更多」失败的可见位置/重试目标不同。
const loadMoreFailed = ref(false)
// 失败页显式记录：重试据此回到同一页，而不是靠 page+1 推断。
const failedPage = ref(0)
// t96/t102：游标 = 当前已加载末行的自包含复合键 (createTime, id)；
// 顶部插入新消息或末行被硬删时按 keyset 续页不跳条。
const cursor = ref('')
let loadSeq = 0
let moreSeq = 0

function idOf(row: MessageRow): string {
  const id = row.id
  return typeof id === 'string' ? id : id === undefined || id === null ? '' : String(id)
}

/**
 * 重拉后行对象整体替换：按消息 id 把展开态迁移到新行。
 * 不做迁移时，markRead() 成功后的 load() 会让「正在看的详情」在标记已读瞬间收起。
 */
function reattachExpanded(previous: MessageRow | null, nextRows: MessageRow[]): MessageRow | null {
  const id = previous ? idOf(previous) : ''
  return id ? (nextRows.find((row) => idOf(row) === id) ?? null) : previous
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

function conversationIdOf(row: MessageRow): string {
  const v = row.conversationId
  return typeof v === 'string' ? v : v === undefined || v === null ? '' : String(v)
}

/**
 * 已读判定（本地乐观态与后端字段的合并规则）：
 * 1) 后端 isRead 是权威：true 已读、false 未读（收件箱接口逐条返回）；
 * 2) readIds 只是写成功到重拉之间的本地乐观桥接，且只能把行标成已读，不能把后端已读翻回未读；
 * 3) 重拉成功后清空 readIds，之后完全以服务端为准；
 * 4) 后端未给 isRead 时才退回未读总数兜底（0 表示全已读）。
 */
function isUnread(row: MessageRow): boolean {
  if (readIds.value.has(conversationIdOf(row))) return false
  if (typeof row.isRead === 'boolean') return !row.isRead
  return unreadTotal.value !== 0
}

const unreadText = computed(() => {
  if (unreadTotal.value < 0) return loading.value ? '未读数加载中…' : '未读数暂不可用'
  if (unreadTotal.value === 0) return '暂无未读消息'
  return '未读 ' + unreadTotal.value + ' 条'
})

async function load(): Promise<void> {
  const seq = ++loadSeq
  invalidateLoadMore()
  loading.value = true
  loadError.value = ''
  markError.value = ''
  try {
    const listResp = await messageApi.listMine(PAGE_SIZE)
    if (seq !== loadSeq) return
    rows.value = (Array.isArray(listResp?.data) ? listResp.data : []) as MessageRow[]
    page.value = 1
    hasMore.value = rows.value.length >= PAGE_SIZE
    cursor.value = hasMore.value ? inboxCursorOf(rows.value[rows.value.length - 1]) : ''
    // 行对象已整体替换：把展开态迁移到同 id 的新行，详情不因重拉而收起。
    expandedRow.value = reattachExpanded(expandedRow.value, rows.value)
    // 重拉成功即服务器权威态：清空本地乐观桥接，之后只看后端 isRead。
    readIds.value = new Set()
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

/** 整表重载会替换 rows：作废在途的「加载更多」，避免旧页追加到新列表。 */
function invalidateLoadMore(): void {
  moreSeq += 1
  loadingMore.value = false
  // 整表重载后旧的「加载更多失败」不再成立：底部错误行必须随之消失。
  loadMoreFailed.value = false
  failedPage.value = 0
}

/** 加载更多：按消息 id 去重追加，保持服务端顺序（时间倒序）。 */
function mergeMessageRows(existing: MessageRow[], incoming: MessageRow[]): MessageRow[] {
  const seen = new Set(existing.map(idOf))
  const merged = [...existing]
  for (const row of incoming) {
    const id = idOf(row)
    if (!id || seen.has(id)) continue
    seen.add(id)
    merged.push(row)
  }
  return merged
}

async function loadMore(targetPage: number = page.value + 1): Promise<void> {
  if (loading.value || loadingMore.value || !hasMore.value) return
  const token = ++moreSeq
  // 模板直绑（@tap="loadMore"）时 Vue 会传事件对象：只接受正整数页码，
  // 其余（事件对象 / 字符串 / 小数 / 非正数）一律忽略并按「下一页」处理。
  const next = Number.isInteger(targetPage) && targetPage > 0 ? targetPage : page.value + 1
  // 顺序续页走后端游标；显式跳页或游标为空时退回旧 offset 分页兼容。
  const useCursor = next === page.value + 1 && cursor.value !== ''
  loadingMore.value = true
  loadMoreFailed.value = false
  loadError.value = ''
  try {
    const resp = useCursor
      ? await messageApi.listMineByCursor(PAGE_SIZE, cursor.value)
      : await messageApi.listMine(PAGE_SIZE, next)
    // 期间整表重载过（load 重置 page=1）或又有一次加载更多：丢弃这次结果。
    if (token !== moreSeq) return
    const incoming = (Array.isArray(resp?.data) ? resp.data : []) as MessageRow[]
    page.value = next
    hasMore.value = incoming.length >= PAGE_SIZE
    cursor.value = hasMore.value ? inboxCursorOf(incoming[incoming.length - 1]) : ''
    rows.value = mergeMessageRows(rows.value, incoming)
  } catch (e: unknown) {
    if (token === moreSeq) {
      loadMoreFailed.value = true
      failedPage.value = next
      loadError.value = describeLoadError('加载更多消息失败', e)
    }
  } finally {
    if (token === moreSeq) loadingMore.value = false
  }
}

/** 底部错误行的重试：加载更多失败就重试那一页，否则整表刷新。 */
function retryFailedPage(): void {
  // 显式回到失败的那一页；没有可重试的页时退回整表刷新。
  if (loadMoreFailed.value && failedPage.value > 0 && hasMore.value) void loadMore(failedPage.value)
  else void load()
}

async function markRead(row: MessageRow): Promise<void> {
  const conversationId = conversationIdOf(row)
  if (!conversationId || markingId.value) return
  markingId.value = conversationId
  markError.value = ''
  try {
    // 已读水位按会话推进：标记该行 conversationId 会同时覆盖同会话的多行。
    await messageApi.markConversationRead(conversationId)
    readIds.value = new Set([...readIds.value, conversationId])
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
      <text class="unread-note">未读数由服务端统计；行已读态来自服务端 isRead，标记后立即重拉。</text>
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
          >{{ markingId === conversationIdOf(row) ? '标记中…' : '标记已读' }}</view>
        </view>
      </view>
      <view v-if="rows.length > 0" class="load-more">
        <view v-if="loadingMore" class="o2-empty-hint" role="status">加载更多…</view>
        <!-- 已有行时顶部横幅（rows.length === 0）不渲染：失败提示与重试必须在这里可见。 -->
        <view v-else-if="loadError" class="o2-error-banner" role="alert">
          <text class="o2-error-text">{{ loadError }}</text>
          <view class="o2-retry" role="button" tabindex="0" aria-label="重试加载消息" @tap="retryFailedPage" @keydown.enter.prevent="retryFailedPage" @keydown.space.prevent="retryFailedPage">重试</view>
        </view>
        <view v-else-if="hasMore" class="o2-retry" role="button" tabindex="0" aria-label="加载更早的消息" @tap="loadMore()" @keydown.enter.prevent="loadMore()" @keydown.space.prevent="loadMore()">加载更早的消息</view>
        <view v-else class="o2-empty-hint">已显示全部 {{ rows.length }} 条消息</view>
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
.load-more {
  display: flex;
  justify-content: center;
  padding: 20rpx 0 8rpx;
}
.card-expand {
  display: flex;
  flex-direction: column;
  gap: 4rpx;
  padding-top: 12rpx;
  border-top: 1rpx solid var(--hairline);
}
</style>
