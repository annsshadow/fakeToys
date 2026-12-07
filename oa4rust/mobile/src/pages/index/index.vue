<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'

type WotAction = { name: string; subname?: string }

import { annApi, attendanceApi, processApi } from '@/services'
import { useSession } from '@/store/session'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { loadList } from '@/utils/loadList'
import { cachedRequest } from '@/utils/requestCache'
import { PENDING_PROBE_SIZE, pendingBadge } from './pendingCount'

type Notice = { id?: string; title?: string; content?: string; createTime?: string }

const session = useSession()
const pendingBadgeText = ref('–')
const pendingOverflow = ref(false)
const todayRecords = ref<number | null>(null)
const loading = ref(false)
const notices = ref<Notice[]>([])
const noticesError = ref('')
const viewNotice = ref<{ title?: string; content?: string; createTime?: string } | null>(null)
const quickActionsOpen = ref(false)
const quickActions: WotAction[] = [
  { name: '发起流程', subname: '创建审批与业务申请' },
  { name: '发布主题', subname: '分享经验与问题' },
  { name: '全局搜索', subname: '快速定位人员和资料' },
]

function displayName(): string {
  return session.user?.name || session.user?.unique || '用户'
}

async function loadPending() {
  loading.value = true
  try {
    // 多取一条做哨兵：后端 count 是本页条数，拿满 51 条才说明还有更多。
    const resp = await processApi.pendingList(1, PENDING_PROBE_SIZE)
    const total = resp.count ?? resp.data?.length ?? 0
    const badge = pendingBadge(total)
    pendingBadgeText.value = badge.text
    pendingOverflow.value = badge.overflow
  } catch {
    pendingBadgeText.value = '–'
    pendingOverflow.value = false
  } finally {
    loading.value = false
  }
}

/** 公告：后端 create_time 倒序，取前 5 条展示；点击看全文。 */
async function loadNotices(force = false) {
  // R137：重试前必须清空上一次的错误，否则成功之后横幅仍挂着旧错误（列表页唯一漏点）。
  noticesError.value = ''
  // 公告为只读高频端点：onShow 复用 TTL 缓存；重试按钮 force 绕过。
  const result = await loadList<Notice>(
    () => cachedRequest('announcement:list', () => annApi.list(), { ttlMs: 30_000, force }),
    {
      previousRows: notices.value,
      label: '公告加载失败',
      map: (data) => (Array.isArray(data) ? (data as Notice[]).slice(0, 5) : []),
    },
  )
  notices.value = result.rows
  if (!result.ok) noticesError.value = result.error
}

/** 今日出勤概览：取今日预检本人打卡记录数（preCheck），非全公司按日聚合统计。 */
async function loadTodayAttendance() {
  try {
    const resp = await attendanceApi.preCheck()
    todayRecords.value = resp.data?.records?.length ?? 0
  } catch {
    todayRecords.value = null
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  loadPending()
  loadNotices()
  loadTodayAttendance()
})

// tabBar 页只能用 switchTab；其余页面（如考勤）必须 navigateTo，否则真机跳转失败。
const TAB_BAR_PAGES = [
  '/pages/index/index',
  '/pages/process/process',
  '/pages/contacts/contacts',
  '/pages/doc/doc',
  '/pages/mine/mine',
]
function goTab(url: string) {
  if (TAB_BAR_PAGES.includes(url)) {
    uni.switchTab({ url })
  } else {
    uni.navigateTo({ url })
  }
}
function goPage(url: string) {
  uni.navigateTo({ url })
}

const quickRoutes: Record<string, string> = {
  '发起流程': '/pages/process/start',
  '发布主题': '/pages/bbs/new',
  '全局搜索': '/pages/search/search',
}

/** R10 今日焦点：聚合已加载的待办/出勤/公告三项状态，一屏可读，全部来自真实 ref。 */
const todayFocus = computed(() => {
  const pending = loading.value ? '…' : pendingBadgeText.value
  const attendance = todayRecords.value === null ? '–' : String(todayRecords.value)
  let notice = '暂无新公告'
  if (notices.value.length > 0) {
    notice = notices.value[0].title || '无标题'
  } else if (noticesError.value) {
    notice = '公告加载失败'
  }
  return { pending, attendance, notice }
})

/** R10 公告摘要预览：取 notices 前 3 条标题+时间，点击走既有 viewNotice 全文弹窗。 */
const noticePreview = computed(() => notices.value.slice(0, 3))

function onQuickActionSelect(event: { index: number }) {
  const action = quickActions[event.index]
  const route = action ? quickRoutes[action.name] : ''
  if (route) goPage(route)
}
</script>

<template>
  <wd-config-provider theme="light">
  <view class="page ai-surface-gradient">
    <view class="index-section" role="region" aria-label="个人概览">
      <view class="hero o2-page-head">
        <view>
          <view class="o2-eyebrow">个人工作台</view>
          <view class="hello o2-title">你好，{{ displayName() }}</view>
          <view class="sub o2-subtitle">今天也把重要事项推进一点点</view>
        </view>
        <view class="hero-action ai-pressable" role="button" tabindex="0" aria-label="打开快捷操作" @tap="quickActionsOpen = true" @keydown.enter="quickActionsOpen = true" @keydown.space.prevent="quickActionsOpen = true">
          <wd-badge :model-value="loading ? undefined : Number(pendingBadgeText) || 0" :max="99" type="danger">
            <text class="hero-action-dot">•••</text>
          </wd-badge>
        </view>
      </view>

      <view class="o2-stat-strip">
        <view class="stat-card ai-brand-fill ai-pressable o2-stat-card" role="button" tabindex="0" aria-label="待办审批" @tap="goTab('/pages/process/process')" @keydown.enter="goTab('/pages/process/process')" @keydown.space.prevent="goTab('/pages/process/process')">
          <view class="stat-num o2-stat-value">
            {{ loading ? '…' : pendingBadgeText }}
          </view>
          <view class="stat-label o2-stat-caption">待办审批{{ pendingOverflow ? ' · 超过 50' : '' }}</view>
        </view>

        <view class="stat-card ai-brand-fill ai-pressable o2-stat-card" role="button" tabindex="0" aria-label="今日出勤" @tap="goTab('/pages/attendance/attendance')" @keydown.enter="goTab('/pages/attendance/attendance')" @keydown.space.prevent="goTab('/pages/attendance/attendance')">
          <view class="stat-num o2-stat-value">{{ todayRecords === null ? '–' : todayRecords }}</view>
          <view class="stat-label o2-stat-caption">今日出勤</view>
        </view>
      </view>

    </view>
    <view class="index-section" role="region" aria-label="今日焦点">
      <!-- today-focus:start -->
      <view class="focus-bento today-focus">
        <view class="focus-card focus-primary ai-pressable" role="button" tabindex="0" aria-label="查看待办审批" @tap="goTab('/pages/process/process')" @keydown.enter="goTab('/pages/process/process')" @keydown.space.prevent="goTab('/pages/process/process')">
          <view class="focus-eyebrow">今日焦点</view>
          <view class="focus-value">{{ todayFocus.pending }}</view>
          <view class="focus-caption">项待办审批等待处理{{ pendingOverflow ? '（超过 50）' : '' }}</view>
          <view class="focus-facts">
            <text class="focus-fact">今日出勤 {{ todayFocus.attendance }}</text>
            <text class="focus-fact">最新公告 {{ todayFocus.notice }}</text>
          </view>
          <view class="focus-cta">立即处理 →</view>
        </view>
        <view class="focus-card focus-secondary ai-pressable" role="button" tabindex="0" aria-label="发起流程" @tap="goPage('/pages/process/start')" @keydown.enter="goPage('/pages/process/start')" @keydown.space.prevent="goPage('/pages/process/start')">
          <view class="focus-eyebrow">快捷动作</view>
          <view class="focus-mini-title">发起流程</view>
          <view class="focus-caption">用三步提交新的审批</view>
        </view>
        <view class="notice-preview">
          <view class="notice-preview-head">公告速览</view>
          <view v-if="noticePreview.length === 0" class="notice-preview-empty" role="alert">{{ todayFocus.notice }}</view>
          <view v-for="n in noticePreview" :key="n.id" class="notice-preview-item ai-pressable" role="button" tabindex="0" :aria-label="n.title || '无标题'" @tap="viewNotice = n" @keydown.enter="viewNotice = n" @keydown.space.prevent="viewNotice = n">
            <text class="notice-preview-title">{{ n.title || '无标题' }}</text>
            <text class="notice-preview-meta">{{ n.createTime }}</text>
          </view>
        </view>
      </view>
      <!-- today-focus:end -->

    </view>
    <view class="index-section" role="region" aria-label="公告与动态">
      <view class="section-card">
        <view class="sec-title"><text class="sec-title-icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 11v2a1 1 0 0 0 1 1h2l4 4V6L6 10H4a1 1 0 0 0-1 1zM14 8a5 5 0 0 1 0 8M17 5a9 9 0 0 1 0 14" /></svg></text>公告</view>
        <view v-if="notices.length === 0 && noticesError" class="sec-error">
          <text class="error-text">{{ noticesError }}</text>
          <view class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="loadNotices(true)" @keydown.enter="loadNotices(true)" @keydown.space.prevent="loadNotices(true)">重试</view>
        </view>
        <view v-else-if="notices.length === 0" class="sec-empty empty-guide">
          <text class="empty-guide-text">暂无公告</text>
          <text class="empty-guide-hint">刷新后再看看最新公告</text>
          <view class="empty-guide-link ai-pressable" role="button" tabindex="0" aria-label="刷新公告" @tap="loadNotices(true)" @keydown.enter="loadNotices(true)" @keydown.space.prevent="loadNotices(true)">刷新公告</view>
        </view>
        <view v-if="noticesError && notices.length > 0" class="sec-error">
          <text class="error-text">{{ noticesError }}</text>
          <view class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="loadNotices(true)" @keydown.enter="loadNotices(true)" @keydown.space.prevent="loadNotices(true)">重试</view>
        </view>
        <view v-for="n in notices" :key="n.id" class="notice o2-list-item" role="button" tabindex="0" :aria-label="n.title || '无标题'" @tap="viewNotice = n" @keydown.enter="viewNotice = n" @keydown.space.prevent="viewNotice = n">
          <view class="notice-title">{{ n.title || '无标题' }}</view>
          <view class="notice-meta">{{ (n.createTime || '').slice(0, 10) }}</view>
        </view>
      </view>

      <view class="section-head">
        <view class="section-heading">常用工作</view>
        <view class="section-hint">按场景聚合，长按右上角可快速操作</view>
      </view>

      <view class="grid">
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="消息" @tap="goPage('/pages/message/message')" @keydown.enter="goPage('/pages/message/message')" @keydown.space.prevent="goPage('/pages/message/message')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M21 15a4 4 0 0 1-4 4H8l-5 3V7a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4z" /></svg></text>
          <text class="cell-text">消息</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="审批" @tap="goTab('/pages/process/process')" @keydown.enter="goTab('/pages/process/process')" @keydown.space.prevent="goTab('/pages/process/process')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 12 2 2 4-4M4 5h16v14H4z" /></svg></text>
          <text class="cell-text">审批</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="文档" @tap="goTab('/pages/doc/doc')" @keydown.enter="goTab('/pages/doc/doc')" @keydown.space.prevent="goTab('/pages/doc/doc')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M8 13h8M8 17h8" /></svg></text>
          <text class="cell-text">文档</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="通讯录" @tap="goTab('/pages/contacts/contacts')" @keydown.enter="goTab('/pages/contacts/contacts')" @keydown.space.prevent="goTab('/pages/contacts/contacts')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75" /></svg></text>
          <text class="cell-text">通讯录</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="考勤" @tap="goPage('/pages/attendance/attendance')" @keydown.enter="goPage('/pages/attendance/attendance')" @keydown.space.prevent="goPage('/pages/attendance/attendance')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 6v6l4 2M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20z" /></svg></text>
          <text class="cell-text">考勤</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="发起流程" @tap="goPage('/pages/process/start')" @keydown.enter="goPage('/pages/process/start')" @keydown.space.prevent="goPage('/pages/process/start')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg></text>
          <text class="cell-text">发起流程</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="会议" @tap="goPage('/pages/meeting/meeting')" @keydown.enter="goPage('/pages/meeting/meeting')" @keydown.space.prevent="goPage('/pages/meeting/meeting')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8M19 8v6M16 11h6" /></svg></text>
          <text class="cell-text">会议</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="日程" @tap="goPage('/pages/calendar/calendar')" @keydown.enter="goPage('/pages/calendar/calendar')" @keydown.space.prevent="goPage('/pages/calendar/calendar')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M8 2v4M16 2v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z" /></svg></text>
          <text class="cell-text">日程</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="论坛" @tap="goPage('/pages/bbs/bbs')" @keydown.enter="goPage('/pages/bbs/bbs')" @keydown.space.prevent="goPage('/pages/bbs/bbs')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M21 15a4 4 0 0 1-4 4H8l-5 3V7a4 4 0 0 1 4-4h10a4 4 0 0 1 4 4z" /></svg></text>
          <text class="cell-text">论坛</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="浏览" @tap="goPage('/pages/browse/browse')" @keydown.enter="goPage('/pages/browse/browse')" @keydown.space.prevent="goPage('/pages/browse/browse')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z" /></svg></text>
          <text class="cell-text">浏览</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="搜索" @tap="goPage('/pages/search/search')" @keydown.enter="goPage('/pages/search/search')" @keydown.space.prevent="goPage('/pages/search/search')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M11 19a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM21 21l-4.35-4.35" /></svg></text>
          <text class="cell-text">搜索</text>
        </view>
        <view class="cell ai-pressable" role="button" tabindex="0" aria-label="回收站" @tap="goPage('/pages/recycle/recycle')" @keydown.enter="goPage('/pages/recycle/recycle')" @keydown.space.prevent="goPage('/pages/recycle/recycle')">
          <text class="cell-emoji"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6h18M8 6V4h8v2M19 6l-1 14H6L5 6M10 11v5M14 11v5" /></svg></text>
          <text class="cell-text">回收站</text>
        </view>
      </view>

      <!-- 公告全文 -->
      <view v-if="viewNotice" class="notice-mask" @tap="viewNotice = null">
        <view class="notice-dialog" @tap.stop>
          <view class="nd-title">{{ viewNotice.title || '无标题' }}</view>
          <view v-if="viewNotice.createTime" class="nd-meta">{{ viewNotice.createTime }}</view>
          <view class="nd-body">{{ viewNotice.content || '（无正文）' }}</view>
          <button class="nd-close" size="mini" tabindex="0" aria-label="关闭公告" @tap="viewNotice = null">关闭</button>
        </view>
      </view>

      <wd-action-sheet
        v-model="quickActionsOpen"
        title="快捷操作"
        cancel-text="取消"
        :actions="quickActions"
        @select="onQuickActionSelect"
      />
    </view>
  </view>
  </wd-config-provider>
</template>

<style scoped>
/* t32 首页公告空态：紧凑布局，保留刷新入口 */
.sec-empty.empty-guide {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: 8rpx;
  padding: 16rpx 0;
}
.sec-empty .empty-guide-text { font-size: var(--font-size-base); font-weight: 600; color: var(--color-text-primary); }
.sec-empty .empty-guide-hint { font-size: var(--font-size-xs); color: var(--color-text-muted); }
.sec-empty .empty-guide-link {
  display: inline-flex; align-items: center; min-height: 44px;
  padding: 0 24rpx; border-radius: 999rpx;
  border: 1rpx solid var(--color-primary);
  background: var(--color-primary-soft); color: var(--color-primary); font-size: var(--font-size-base);
}

.page {
  padding: var(--space-page-gutter);
}
/* P0-2 分层 bento：主卡跨列、次卡紧凑，尺寸与层级不再等宽平铺。 */
.focus-bento {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-3);
  margin-bottom: var(--space-5);
}
.focus-card {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  min-height: 100px;
  padding: var(--space-4);
  border-radius: var(--radius-lg);
  box-shadow: var(--elev-1);
  box-sizing: border-box;
}
.focus-primary {
  grid-column: span 2;
  min-height: 128px;
  background: var(--brand);
  color: var(--surface);
}
.focus-secondary {
  grid-column: span 2;
  min-height: 88px;
  background: var(--surface);
  border: 1rpx solid var(--hairline);
}
.focus-eyebrow {
  font-size: var(--font-size-xs);
  font-weight: var(--font-weight-semibold);
  letter-spacing: 0.08em;
  opacity: 0.82;
}
.focus-value {
  margin-top: var(--space-2);
  font-size: var(--font-size-3xl);
  line-height: var(--line-height-tight);
  font-weight: var(--font-weight-bold);
  font-variant-numeric: tabular-nums;
}
.focus-caption {
  margin-top: var(--space-1);
  font-size: var(--font-size-sm);
  color: var(--ink-secondary);
}
.focus-primary .focus-caption,
.focus-primary .focus-eyebrow { color: var(--surface); opacity: 0.9; }
.focus-mini-title {
  margin-top: var(--space-2);
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  color: var(--ink);
}
.focus-cta {
  margin-top: var(--space-3);
  align-self: flex-start;
  padding: var(--space-1) var(--space-3);
  border-radius: var(--radius-full);
  background: rgba(255, 255, 255, 0.2);
  font-size: var(--font-size-xs);
}
.hero {
  margin-bottom: var(--space-2);
}
.hello {
  color: var(--color-text-primary);
}
.sub {
  color: var(--color-text-secondary);
}
.hero-action {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: var(--touch-target-min);
  min-height: var(--touch-target-min);
  border-radius: var(--radius-full);
  background: var(--color-primary-soft);
}
.hero-action-dot {
  color: var(--color-primary);
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-bold);
  line-height: 1;
  letter-spacing: 2rpx;
}
.stat-card {
  background: var(--color-primary);
  color: var(--color-surface);
  padding: var(--space-4);
  text-align: left;
}
.stat-num {
  font-variant-numeric: tabular-nums;
}
.stat-label {
  opacity: 0.88;
}
.grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: var(--space-3);
  margin-bottom: var(--space-4);
}
.grid .cell:first-child {
  grid-column: span 3;
  flex-direction: row;
  align-items: center;
  justify-content: flex-start;
  gap: var(--space-3);
  min-height: 56px;
}
.cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  min-height: 76px;
  padding: var(--space-3) var(--space-2);
  border: 1rpx solid var(--color-divider);
  border-radius: var(--radius-lg);
  background: var(--color-surface);
  box-shadow: var(--elev-1);
}
.cell-emoji {
  display: inline-flex;
  width: 22px;
  height: 22px;
  color: var(--color-primary);
}
.cell-emoji svg {
  width: 100%;
  height: 100%;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.cell-text {
  margin-top: var(--space-2);
  font-size: var(--font-size-sm);
  color: var(--color-text-secondary);
}
.section-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-3);
}
.section-heading {
  font-size: var(--font-size-xl);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-primary);
  letter-spacing: -0.01em;
}
.section-hint {
  font-size: var(--font-size-xs);
  color: var(--color-text-muted);
}

.section-card {
  background: var(--color-surface);
  border: 1rpx solid var(--color-divider);
  border-radius: var(--radius-lg);
  padding: var(--space-4);
  margin-bottom: var(--space-4);
  box-shadow: var(--elev-1);
}
.sec-title {
  font-size: var(--font-size-lg);
  font-weight: var(--font-weight-semibold);
  color: var(--color-text-primary);
  margin-bottom: var(--space-2);
}
.sec-title-icon {
  display: inline-flex;
  width: 14px;
  height: 14px;
  margin-right: 8rpx;
  vertical-align: -4rpx;
  color: var(--color-primary);
}
.sec-title-icon svg {
  width: 100%;
  height: 100%;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.sec-empty {
  color: var(--color-text-secondary);
  font-size: var(--font-size-base);
  padding: 12rpx 0;
}
.sec-error {
  color: var(--color-error);
  font-size: var(--font-size-base);
  padding: 12rpx 0;
}
.error-text {
  display: block;
  margin-bottom: 8rpx;
  line-height: 1.5;
}
.retry-btn {
  display: inline-block;
  padding: 8rpx 24rpx;
  border-radius: var(--radius-md);
  border: 1rpx solid var(--color-error);
  color: var(--color-error);
  font-size: var(--font-size-base);
}
.notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: var(--touch-target-min);
  padding: var(--space-2) 0;
  border-bottom: 1px solid var(--color-divider);
}
.notice:last-of-type {
  border-bottom: none;
}
.notice-title {
  flex: 1;
  font-size: var(--font-size-md);
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.notice-meta {
  flex-shrink: 0;
  margin-left: 16rpx;
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
.notice-mask {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.55);
  z-index: 100;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-6);
}
.notice-dialog {
  background: var(--color-surface);
  border-radius: var(--radius-lg);
  padding: 32rpx;
  width: 100%;
  max-height: 80vh;
  overflow-y: auto;
  box-sizing: border-box;
}
.nd-title {
  font-size: var(--font-size-2xl);
  font-weight: 700;
  color: var(--color-text-primary);
}
.nd-meta {
  margin-top: 8rpx;
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
.nd-body {
  margin-top: 20rpx;
  font-size: var(--font-size-md);
  color: var(--color-text-secondary);
  line-height: 1.7;
  white-space: pre-wrap;
  word-break: break-word;
}
.nd-close {
  margin-top: var(--space-3);
  background: var(--color-primary);
  color: var(--color-surface);
  font-size: var(--font-size-sm);
}

/* R10 今日焦点聚合区：待办/出勤/公告一屏可读，全部走语义 token */
.today-focus .focus-facts {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2);
  margin-top: var(--space-2);
}
.today-focus .focus-fact {
  font-size: var(--font-size-xs);
  color: var(--surface);
  opacity: 0.9;
}
.notice-preview {
  margin-top: var(--space-3);
  padding: var(--space-3);
  border-radius: var(--radius-lg);
  border: 1rpx solid var(--hairline);
  background: var(--surface);
}
.notice-preview-head {
  font-size: var(--font-size-sm);
  font-weight: var(--font-weight-semibold);
  color: var(--ink);
  margin-bottom: var(--space-2);
}
.notice-preview-empty {
  font-size: var(--font-size-sm);
  color: var(--ink-secondary);
  padding: var(--space-2) 0;
}
.notice-preview-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  min-height: var(--touch-target-min);
  padding: var(--space-2) 0;
  border-bottom: 1px solid var(--color-divider);
}
.notice-preview-item:last-of-type {
  border-bottom: none;
}
.notice-preview-title {
  flex: 1;
  font-size: var(--font-size-md);
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.notice-preview-meta {
  flex-shrink: 0;
  margin-left: var(--space-3);
  font-size: var(--font-size-xs);
  color: var(--color-text-secondary);
}
</style>