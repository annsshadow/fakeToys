<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onHide, onLoad, onShow, onUnload } from '@dcloudio/uni-app'
import { computed, nextTick, ref } from 'vue'
import type { MessageRow } from '@/services'
import { messageApi, messageConversationId } from '@/services'
import { useSession } from '@/store/session'
import { ensureAuthenticated } from '@/utils/auth-guard'
import {
  isNetworkError,
  // biome-ignore lint/correctness/noUnusedImports: Vue template consumes the offline copy.
  NETWORK_OFFLINE_TEXT,
  type NetworkStatusApi,
  networkOffline,
  shouldMarkOffline,
  watchNetworkStatus,
} from '@/utils/networkStatus'
import { describeChatError, loadChatHistoryPage, mergeOlderMessages, messageWasSent } from './chatHistory'
import { CHAT_POLL_INTERVAL_MS, type ChatPollHandle, mergeNewerMessages, startChatPolling } from './chatPolling'
import { isNearBottom, pendingAfterAppend, type ScrollMetrics, shouldFollowToLatest } from './chatScroll'

const session = useSession()
const conversationId = ref('')
const title = ref('会话')
const msgs = ref<MessageRow[]>([])
const loading = ref(false)
const text = ref('')
const sending = ref(false)
const myUnique = computed(() => session.user?.unique ?? '')
// R108：历史分页状态（旧实现固定第 1 页 200 条，超出的更早消息静默丢失）
const historyPage = ref(1)
const historyHasMore = ref(false)
const historyError = ref('')
const loadingOlder = ref(false)
// R148：滚动跟随。旧实现没有任何滚动定位，进入会话停在最旧消息处，发消息也不跟到底。
const scrollIntoView = ref('')
const scrollMetrics = ref<ScrollMetrics | null>(null)
const pendingCount = ref(0)

function scrollToLatest() {
  pendingCount.value = 0
  // scroll-into-view 对同一个值不会重复触发，先清空再在下一帧设回。
  scrollIntoView.value = ''
  void nextTick(() => {
    scrollIntoView.value = 'chat-bottom'
  })
}

function onScroll(e: { detail: ScrollMetrics }) {
  scrollMetrics.value = e.detail
  if (isNearBottom(e.detail)) pendingCount.value = 0
}

function afterMessagesChanged(added: number) {
  const follow = shouldFollowToLatest(scrollMetrics.value)
  pendingCount.value = pendingAfterAppend(pendingCount.value, added, follow)
  if (follow) scrollToLatest()
}

function keepConversation(rows: MessageRow[]): MessageRow[] {
  return rows.filter((m) => messageConversationId(m as Record<string, unknown>) === conversationId.value)
}

// R140：进入会话后自动刷新新消息（旧实现只在 onLoad 拉一次，之后对方发来的消息永远不出现）。
const CHAT_POLL_PAGE_SIZE = 50
let pageVisible = false
let historyReady = false
let poller: ChatPollHandle | null = null
// R144：系统网络状态监听；onShow/onHide 可能多次触发，必须只注册一份。
let unwatchNetwork: (() => void) | null = null

async function markConversationRead() {
  try {
    await messageApi.markRead(conversationId.value)
  } catch (err) {
    // R139：自动已读失败不打扰用户，但必须留可诊断痕迹，避免线上无从排查。
    console.warn('[chat] markRead failed', err)
  }
}

function stopPolling() {
  if (!poller) return
  poller.stop()
  poller = null
}

function startPolling() {
  if (!pageVisible || !historyReady || !conversationId.value || poller) return
  poller = startChatPolling<MessageRow>({
    intervalMs: CHAT_POLL_INTERVAL_MS,
    loadLatest: async () => {
      const page = await loadChatHistoryPage<MessageRow>(
        (convId, pageNo, size) => messageApi.msgHistory(convId, pageNo, size),
        conversationId.value,
        1,
        CHAT_POLL_PAGE_SIZE,
      )
      return keepConversation(page.messages)
    },
    onLatest: (rows) => {
      // 收到一次成功响应即说明网络恢复，立即撤掉断网提示。
      networkOffline.value = false
      if (rows.length === 0) return
      const before = msgs.value.length
      msgs.value = mergeNewerMessages(msgs.value, rows)
      const added = msgs.value.length - before
      if (added > 0) {
        afterMessagesChanged(added)
        void markConversationRead()
      }
    },
    // 轮询失败不弹提示（用户无操作），但要留可诊断痕迹；连续网络失败才点亮断网态。
    onError: (err, failures) => {
      console.warn('[chat] poll failed', err)
      if (shouldMarkOffline(failures, err)) networkOffline.value = true
    },
  })
}

onShow(() => {
  pageVisible = true
  if (!unwatchNetwork) unwatchNetwork = watchNetworkStatus(uni as unknown as NetworkStatusApi)
  startPolling()
})
onHide(() => {
  pageVisible = false
  stopPolling()
  unwatchNetwork?.()
  unwatchNetwork = null
})
onUnload(() => {
  pageVisible = false
  stopPolling()
  unwatchNetwork?.()
  unwatchNetwork = null
})

onLoad(async (options) => {
  if (!(await ensureAuthenticated())) {
    uni.navigateBack()
    return
  }
  conversationId.value = options?.id ? decodeURIComponent(options.id) : ''
  title.value = options?.name ? decodeURIComponent(options.name) : '会话'
  if (!conversationId.value) return
  void loadHistory()
})

async function loadHistory() {
  loading.value = true
  historyError.value = ''
  try {
    const result = await loadChatHistoryPage<MessageRow>(
      (convId, page, size) => messageApi.msgHistory(convId, page, size),
      conversationId.value,
      1,
    )
    // 后端已按会话过滤；此处保留一次防御性过滤，并按时间正序展示。
    msgs.value = mergeOlderMessages<MessageRow>([], keepConversation(result.messages))
    historyPage.value = result.page
    historyHasMore.value = result.hasMore
    historyReady = true
    networkOffline.value = false
    // 首屏直接定位到最新：消息按旧→新渲染，默认停在顶部会先看到最早的消息。
    afterMessagesChanged(msgs.value.length)
    startPolling()
  } catch (e) {
    msgs.value = []
    historyError.value = describeChatError('消息加载失败', e)
    // 首次加载就撞上断网：不等轮询累计次数，直接给出可感知的断网态。
    if (isNetworkError(e)) networkOffline.value = true
  } finally {
    loading.value = false
    // 进入会话即标记已读（失败不阻塞展示）。
    await markConversationRead()
  }
}

async function loadOlder() {
  if (loading.value || loadingOlder.value || !historyHasMore.value) return
  loadingOlder.value = true
  historyError.value = ''
  try {
    const result = await loadChatHistoryPage<MessageRow>(
      (convId, page, size) => messageApi.msgHistory(convId, page, size),
      conversationId.value,
      historyPage.value + 1,
    )
    msgs.value = mergeOlderMessages<MessageRow>(msgs.value, keepConversation(result.messages))
    historyPage.value = result.page
    historyHasMore.value = result.hasMore
  } catch (e) {
    historyError.value = describeChatError('历史消息加载失败', e)
  } finally {
    loadingOlder.value = false
  }
}

async function send() {
  const content = text.value.trim()
  if (!content || !conversationId.value || sending.value) return
  sending.value = true
  try {
    const resp = await messageApi.send(conversationId.value, content, myUnique.value || 'me')
    // R259：HTTP 200 不代表落库——非成员等业务错误信封、sent=false 都表示没发出去。
    // 只在服务端确认 sent===true 时才落本地占位行并清输入框，避免留下永不回显的假成功气泡。
    if (!messageWasSent(resp)) throw new Error('消息未送达，请重试')
    msgs.value = [
      ...msgs.value,
      {
        id: `local-${Date.now()}`,
        conversationId: conversationId.value,
        content,
        sender: myUnique.value || 'me',
        type: 'text',
      },
    ]
    afterMessagesChanged(1)
    text.value = ''
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '发送失败', icon: 'none' })
  } finally {
    sending.value = false
  }
}
</script>

<template>
  <view class="chat ai-surface-gradient">
    <view class="head ai-brand-fill" role="region" aria-label="会话信息">
      {{ title }}
    </view>

    <view v-if="networkOffline" class="offline-banner">{{ NETWORK_OFFLINE_TEXT }}</view>

    <scroll-view class="body" role="region" aria-label="消息记录" scroll-y :scroll-into-view="scrollIntoView" @scroll="onScroll">
      <view v-if="loading" class="ai-skeleton-list" aria-hidden="true">
        <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
        <view class="ai-skeleton-line short"></view>
      </view>
      <view v-else-if="msgs.length === 0 && historyError" class="tip tip-error">
        <view class="error-text">{{ historyError }}</view>
        <view class="retry-btn" role="button" tabindex="0" aria-label="重试加载聊天历史" @tap="loadHistory" @keydown.enter.prevent="loadHistory" @keydown.space.prevent="loadHistory">重试</view>
      </view>
      <view v-else-if="msgs.length === 0" class="tip">暂无消息</view>
      <view v-else>
        <view v-if="historyError" class="tip tip-error">
          <view class="error-text">{{ historyError }}</view>
          <view class="retry-btn" role="button" tabindex="0" aria-label="重试加载更早消息" @tap="loadOlder" @keydown.enter.prevent="loadOlder" @keydown.space.prevent="loadOlder">重试</view>
        </view>
        <view v-else-if="loadingOlder" class="tip">加载更早消息…</view>
        <view v-else-if="historyHasMore" class="load-older" role="button" tabindex="0" aria-label="加载更早的聊天消息" @tap="loadOlder" @keydown.enter.prevent="loadOlder" @keydown.space.prevent="loadOlder">加载更早消息</view>
        <view v-else class="tip tip-end">没有更早的消息了</view>
        <view v-for="m in msgs" :key="m.id" class="row" :class="{ me: m.sender === myUnique }">
          <view class="bubble">{{ m.content }}</view>
        </view>
      </view>
      <view id="chat-bottom" class="bottom-anchor"></view>
    </scroll-view>

    <view v-if="pendingCount > 0" class="new-msg" role="button" tabindex="0" :aria-label="pendingCount + ' 条新消息，点击查看'" @tap="scrollToLatest" @keydown.enter.prevent="scrollToLatest" @keydown.space.prevent="scrollToLatest">{{ pendingCount }} 条新消息</view>

    <view class="composer" role="region" aria-label="消息输入">
      <input v-model="text" class="input" type="text" placeholder="发消息…" aria-label="消息内容" confirm-type="send" @confirm="send" />
      <button class="send" size="mini" type="primary" :disabled="sending || !text.trim()" @tap="send">
        发送
      </button>
    </view>
  </view>
</template>

<style scoped>
.chat {
  position: relative;
  display: flex;
  flex-direction: column;
  height: 100vh;
  background: var(--color-bg-page);
}
.bottom-anchor {
  height: 1rpx;
}
.new-msg {
  position: absolute;
  left: 50%;
  bottom: 160rpx;
  transform: translateX(-50%);
  padding: 12rpx 28rpx;
  border-radius: 32rpx;
  background: var(--color-primary);
  color: var(--color-surface);
  font-size: 26rpx;
  box-shadow: 0 4rpx 16rpx rgba(45, 140, 240, 0.35);
  z-index: 2;
}
.head {
  padding: 24rpx 32rpx;
  background: var(--color-surface);
  font-size: 32rpx;
  font-weight: 700;
  color: var(--color-text-primary);
  text-align: center;
}
.offline-banner {
  padding: 16rpx 24rpx;
  background: var(--color-warning-bg);
  color: var(--color-warning-text);
  font-size: 26rpx;
  text-align: center;
}
.body {
  flex: 1;
  padding: 24rpx;
  box-sizing: border-box;
}
.tip {
  padding: 80rpx 0;
  text-align: center;
  color: var(--color-text-secondary);
  font-size: 28rpx;
}
.tip-error {
  color: var(--color-error);
}
.tip-end {
  color: var(--color-placeholder);
}
.error-text {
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
.load-older {
  padding: 24rpx 0;
  text-align: center;
  color: var(--color-primary);
  font-size: 26rpx;
}
.row {
  display: flex;
  margin-bottom: 20rpx;
}
.row.me {
  justify-content: flex-end;
}
.bubble {
  max-width: 70%;
  padding: 16rpx 24rpx;
  border-radius: 16rpx;
  background: var(--color-surface);
  color: var(--color-text-primary);
  font-size: 28rpx;
  word-break: break-all;
}
.row.me .bubble {
  background: var(--color-primary);
  color: var(--color-surface);
}
.composer {
  display: flex;
  align-items: center;
  gap: 16rpx;
  padding: 16rpx 24rpx;
  background: var(--color-surface);
}
.input {
  flex: 1;
  border: 1px solid var(--color-border);
  border-radius: 32rpx;
  padding: 14rpx 24rpx;
  font-size: 28rpx;
  background: var(--color-bg-page);
}
</style>