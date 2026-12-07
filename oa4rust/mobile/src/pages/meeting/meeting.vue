<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 会议（阶段 G / F2）——移动场景刚需：我的会议 + 接受/拒绝/确认/签到。
 * 端点全部对齐 meeting_assemble_control 已注册路由（见 services/index.ts meetingApi）。
 */
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { type MeetingRow, meetingApi } from '@/services'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { createLatestGate } from '@/utils/latest'
import { listState, loadList } from '@/utils/loadList'
import { MEETING_PAGE_SIZE, meetingHasMore, mergeMeetingRows } from './meetingList'
import { meetingStatusText } from './meetingStatus'

type TabKey = 'wait' | 'confirm' | 'mine'

const TABS: Array<{ key: TabKey; label: string }> = [
  { key: 'wait', label: '待接受' },
  { key: 'confirm', label: '待确认' },
  { key: 'mine', label: '我的会议' },
]

const tab = ref<TabKey>('wait')
const rows = ref<MeetingRow[]>([])
const loading = ref(false)
const loadingMore = ref(false)
const loadError = ref('')
const page = ref(1)
const hasMore = ref(false)
// 页签/加载更多的在途请求只认最新一次，见 utils/latest。
const listGate = createLatestGate()
const busyId = ref('')
const listView = computed(() =>
  listState({ loading: loading.value, loaded: true, count: rows.value.length, error: loadError.value }),
)

async function load(previousRows: MeetingRow[] = rows.value): Promise<void> {
  // 页签切得快时旧请求会晚到：只认最新一次，过期响应不写 rows/hasMore。
  const token = listGate.begin()
  const targetTab = tab.value
  loading.value = true
  loadError.value = ''
  const result = await loadList<MeetingRow>(
    () => {
      if (targetTab === 'wait') return meetingApi.invitedWait()
      if (targetTab === 'confirm') return meetingApi.waitConfirm()
      return meetingApi.applied(1, MEETING_PAGE_SIZE)
    },
    { previousRows, label: '会议加载失败' },
  )
  if (!listGate.isLatest(token)) return
  rows.value = result.rows
  page.value = 1
  // 只有「我的会议」端点支持分页；待接受/待确认返回全量，不提供加载更多。
  hasMore.value = targetTab === 'mine' && result.ok && meetingHasMore(result.rows.length)
  if (!result.ok) loadError.value = result.error
  loading.value = false
}

async function loadMore(): Promise<void> {
  if (loading.value || loadingMore.value || !hasMore.value || tab.value !== 'mine') return
  const token = listGate.begin()
  const targetTab = tab.value
  loadingMore.value = true
  loadError.value = ''
  const next = page.value + 1
  const result = await loadList<MeetingRow>(() => meetingApi.applied(next, MEETING_PAGE_SIZE), {
    previousRows: rows.value,
    label: '更多会议加载失败',
  })
  // 加载期间切了页签：这一页属于旧页签，丢弃，避免把旧数据并进新列表。
  if (!listGate.isLatest(token) || tab.value !== targetTab) {
    loadingMore.value = false
    return
  }
  if (result.ok) {
    rows.value = mergeMeetingRows(rows.value, result.rows)
    page.value = next
    hasMore.value = meetingHasMore(result.rows.length)
  } else {
    // 加载更多失败保留已加载的行，只提示错误。
    loadError.value = result.error
  }
  loadingMore.value = false
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  void load()
})

function switchTab(key: TabKey): void {
  if (tab.value === key) return
  tab.value = key
  // 页签是用户主动换数据源，失败时显示该页签自己的错误，不沿用旧页签的行。
  void load([])
}

async function act(id: string, fn: () => Promise<unknown>, okText: string, flagKey: string): Promise<void> {
  if (busyId.value) return
  busyId.value = id
  try {
    const resp: any = await fn()
    const typeOk = resp?.type === 'success' || (resp?.type === undefined && resp?.success !== false)
    const flag = resp?.data?.[flagKey] ?? resp?.[flagKey]
    if (typeOk && flag === true) {
      uni.showToast({ title: okText, icon: 'success' })
      await load()
    } else {
      uni.showToast({ title: resp?.message || '操作未生效，请刷新后重试', icon: 'none' })
    }
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '操作失败', icon: 'none' })
  } finally {
    busyId.value = ''
  }
}

const accept = (m: MeetingRow) => act(m.id, () => meetingApi.accept(m.id), '已接受', 'accepted')
const reject = (m: MeetingRow) => act(m.id, () => meetingApi.reject(m.id), '已拒绝', 'rejected')
const allow = (m: MeetingRow) => act(m.id, () => meetingApi.confirmAllow(m.id), '已确认出席', 'confirmed')
const deny = (m: MeetingRow) => act(m.id, () => meetingApi.confirmDeny(m.id), '已确认缺席', 'denied')
const checkin = (m: MeetingRow) => act(m.id, () => meetingApi.checkin(m.id), '签到成功', 'checkedIn')

// 签到码（checkin/code）：组织者在会上出示给参会人扫码
const codeText = ref('')
async function showCode(m: MeetingRow): Promise<void> {
  try {
    const r = await meetingApi.checkinCode(m.id)
    codeText.value = String((r as { data?: { checkinCode?: string; code?: string } }).data?.checkinCode ?? (r as { data?: { code?: string } }).data?.code ?? '') || '暂无签到码'
  } catch (e) {
    codeText.value = e instanceof Error ? e.message : '获取签到码失败'
  }
}

function titleOf(m: MeetingRow): string {
  return String(m.title ?? m.name ?? '未命名会议')
}
function fmtRange(m: MeetingRow): string {
  const s = m.startTime ? String(m.startTime) : ''
  const e = m.endTime ? String(m.endTime) : ''
  if (!s && !e) return '时间待定'
  return e ? `${s} ~ ${e}` : s
}
function statusText(m: MeetingRow): string {
  return meetingStatusText(m)
}
const emptyText = computed(() =>
  tab.value === 'wait' ? '暂无待接受的会议邀请' : tab.value === 'confirm' ? '暂无待确认的会议' : '暂无会议',
)
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="filter-section" role="region" aria-label="会议筛选">
    <view class="tabs ai-brand-fill">
      <view
        v-for="t in TABS"
        :key="t.key"
        class="tab ai-brand-fill"
        :class="{ on: tab === t.key }"
        role="button"
        tabindex="0"
        :aria-label="t.label"
        @tap="switchTab(t.key)"
        @keydown.enter="switchTab(t.key)"
        @keydown.space.prevent="switchTab(t.key)"
      >
        {{ t.label }}
      </view>
    </view>

    <view v-if="listView === 'loading'" class="skeleton" aria-hidden="true">
      <view v-for="i in 3" :key="i" class="o2-skeleton skeleton-row"></view>
    </view>
    <view v-else-if="listView === 'error'" class="tip tip-error">
      <view class="error-text">{{ loadError }}</view>
      <view class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="load()" @keydown.enter="load()" @keydown.space.prevent="load()">重试</view>
    </view>
    <view v-else-if="listView === 'empty'" class="o2-empty empty-guide">
      <view class="o2-empty-icon" aria-hidden="true"></view>
      <text class="o2-empty-text">{{ emptyText }}</text>
      <text class="empty-guide-hint">换个页签看看或刷新</text>
      <view class="empty-guide-actions">
        <view class="empty-guide-link ai-pressable" role="button" tabindex="0" aria-label="刷新" @tap="load()" @keydown.enter="load()" @keydown.space.prevent="load()">刷新</view>
        <view class="empty-guide-link ai-pressable primary" role="button" tabindex="0" aria-label="换个页签" @tap="switchTab(tab === 'mine' ? 'wait' : 'mine')" @keydown.enter="switchTab(tab === 'mine' ? 'wait' : 'mine')" @keydown.space.prevent="switchTab(tab === 'mine' ? 'wait' : 'mine')">换个页签</view>
      </view>
    </view>
    </view>
    <view class="list-section" role="region" aria-label="会议卡片列表">
    <view v-for="m in rows" :key="m.id" class="card o2-list-item">
      <view class="card-head">
        <text class="card-title">{{ titleOf(m) }}</text>
        <text class="card-status">{{ statusText(m) }}</text>
      </view>
      <view class="card-meta">{{ fmtRange(m) }}</view>

      <view v-if="tab === 'wait'" class="actions">
        <button class="btn" :disabled="!!busyId" @tap="accept(m)">接受</button>
        <button class="btn ghost" :disabled="!!busyId" @tap="reject(m)">拒绝</button>
      </view>
      <view v-else-if="tab === 'confirm'" class="actions">
        <button class="btn" :disabled="!!busyId" @tap="allow(m)">确认出席</button>
        <button class="btn ghost" :disabled="!!busyId" @tap="deny(m)">确认缺席</button>
      </view>
      <view v-else class="actions">
        <button class="btn" :disabled="!!busyId" @tap="checkin(m)">签到</button>
        <button class="btn ghost" :disabled="!!busyId" @tap="showCode(m)">签到码</button>
      </view>
    </view>

    <view v-if="tab === 'mine' && rows.length > 0" class="footer">
      <view v-if="loadError" class="tip-error footer-error">
        <text class="error-text">{{ loadError }}</text>
        <view class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="loadMore" @keydown.enter="loadMore" @keydown.space.prevent="loadMore">重试</view>
      </view>
      <view v-else-if="loadingMore">加载更多…</view>
      <view v-else-if="hasMore" class="load-more" role="button" tabindex="0" aria-label="加载更多" @tap="loadMore" @keydown.enter="loadMore" @keydown.space.prevent="loadMore">加载更多</view>
      <view v-else>已加载 {{ rows.length }} 条</view>
    </view>
    </view>
    <view v-if="codeText" class="code-section" role="region" aria-label="签到码弹窗">
    <view class="code-mask" @tap="codeText = ''">
      <view class="code-dialog" @tap.stop>
        <view class="code-title">签到码</view>
        <text class="code-body">{{ codeText }}</text>
        <button class="btn" @tap="codeText = ''">关闭</button>
      </view>
    </view>
    </view>
  </view>
</template>

<style scoped>
/* t32 空态引导：明确文案 + 可点击入口，不伪造数据 */
.empty-guide {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12rpx;
  padding: 56rpx 32rpx;
  text-align: center;
  color: var(--color-text-secondary);
}
.empty-guide-emoji {
  font-size: 64rpx;
  line-height: 1.2;
}
.empty-guide-text {
  font-size: 30rpx;
  font-weight: 600;
  color: var(--color-text-primary);
}
.empty-guide-hint {
  font-size: 24rpx;
  line-height: 1.6;
  color: var(--color-text-muted);
}
.empty-guide-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 16rpx;
  margin-top: 12rpx;
}
.empty-guide-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 28rpx;
  border-radius: 999rpx;
  border: 1rpx solid var(--color-border);
  color: var(--color-text-secondary);
  font-size: 26rpx;
}
.empty-guide-link.primary {
  background: var(--color-primary-soft);
  border-color: var(--color-primary);
  color: var(--color-primary);
}

.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 24rpx;
  box-sizing: border-box;
}
.tabs {
  display: flex;
  gap: 12rpx;
  margin-bottom: 24rpx;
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
.card {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 24rpx;
  margin-bottom: 20rpx;
}
.card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.card-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.card-status {
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.card-meta {
  margin-top: 10rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.actions {
  display: flex;
  gap: 16rpx;
  margin-top: 20rpx;
}
.btn {
  flex: 1;
  font-size: 28rpx;
  background: var(--color-primary);
  color: var(--color-surface);
  border-radius: 12rpx;
}
.btn.ghost {
  background: var(--color-surface);
  color: var(--color-text-body);
  border: 1px solid var(--color-border-strong);
}
.btn[disabled] {
  background: var(--color-placeholder);
}
.tip {
  color: var(--color-text-secondary);
  font-size: 26rpx;
  text-align: center;
  padding: 80rpx 0;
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
.footer {
  padding: 8rpx 0 40rpx;
  text-align: center;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.footer-error {
  color: var(--color-error);
}
.load-more {
  display: inline-block;
  padding: 10rpx 36rpx;
  color: var(--color-primary);
  font-size: 26rpx;
}
.error-banner {
  padding: 24rpx 32rpx;
  text-align: center;
  background: var(--color-error-tint);
  border-bottom: 1px solid var(--color-divider);
  margin-bottom: 20rpx;
}
.code-mask {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.45);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 99;
}
.code-dialog {
  width: 560rpx;
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 32rpx;
  text-align: center;
}
.code-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
  margin-bottom: 16rpx;
}
.code-body {
  display: block;
  font-size: 34rpx;
  color: var(--color-primary);
  letter-spacing: 4rpx;
  word-break: break-all;
  margin-bottom: 24rpx;
}
/* R293：首屏加载用骨架屏替代文字提示。 */
.skeleton {
  display: flex;
  flex-direction: column;
  gap: 20rpx;
}
.skeleton-row {
  height: 150rpx;
  border-radius: 16rpx;
}
</style>