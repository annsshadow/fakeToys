<template>
  <view class="page-root">
    <view class="pad safe-bottom">
      <view class="section-kicker r5-section r5-enter">
        <text class="section-kicker-cn">终局与日常</text>
        <text class="section-kicker-en">DAILY OPS · RULE ENGINE</text>
        <text class="r3-ai-badge">AI</text>
      </view>
      <view v-if="!loading && !summaryError" class="r3-kpi r5-enter">
        <view class="r3-kpi-main">
          <text class="r3-kpi-num">{{ pendingTotal }} 项待领</text>
          <text class="r3-kpi-label">签到 · 任务 · 邮件 · 离线收益</text>
          <text class="r3-kpi-sub">任务与邮件按北京时间每日 / 每周重置</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ signIn.can_sign ? '待签' : '已签' }}</text>
          <text class="r3-kpi-label">今日签到</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ offlineCoin }}</text>
          <text class="r3-kpi-label">离线金币</text>
        </view>
      </view>
      <view v-if="!loading && !summaryError" class="r3-ai r5-enter">
        <view class="r3-ai-head">
          <text class="r3-ai-badge">AI</text>
          <text class="r3-ai-title">AI 今日行动建议</text>
          <text class="r3-ai-engine">规则引擎</text>
        </view>
        <text class="r3-ai-conclusion">{{ advice.conclusion }}</text>
        <text class="r3-ai-basis">依据：签到状态 · 每日/周常任务 · 邮件 · 离线收益 · 更新于本次进入</text>
        <text
          class="r3-ai-cta"
          role="button"
          tabindex="0"
          @click="onAdviceClick()"
          @keydown.enter="onAdviceClick()"
          @keydown.space.prevent="onAdviceClick()"
        >{{ advice.cta }}</text>
      </view>
      <view v-if="loading" class="card" role="status" aria-busy="true" aria-label="数据加载中">
        <text class="muted">加载中…</text>
      </view>
      <view v-else-if="!loading" class="card endgame-card">
        <view class="card-title">今日待办</view>
        <view
          v-for="row in todoRows"
          :key="row.key"
          class="todo-row list-row"
          :class="{ done: row.done, failed: row.failed }"
          role="button"
          tabindex="0"
          :aria-label="row.action"
          @click="onTodoClick(row)"
          @keydown.enter="onTodoClick(row)"
          @keydown.space.prevent="onTodoClick(row)"
        >
          <text class="todo-icon">{{ row.failed ? '?' : row.done ? '✓' : '!' }}</text>
          <view class="flex-1">
            <text class="todo-title">{{ row.title }}</text>
            <text class="dim" style="display: block">{{ row.detail }}</text>
          </view>
          <text class="todo-badge" :class="{ off: row.done }">{{ row.badge }}</text>
        </view>
      </view>
      <view v-if="!loading && !summaryError && failedItems.length" class="card" role="status">
        <text class="muted" style="color: var(--warn)">部分数据加载失败：{{ failedItems.join(' · ') }}</text>
        <text class="dim" style="display: block; margin-top: 8rpx">未加载项不代表「已领完」，可重试刷新后再确认。</text>
        <text class="link" role="button" tabindex="0" @click="reloadSummary" @keydown.enter="reloadSummary" @keydown.space.prevent="reloadSummary">重试 →</text>
      </view>
      <view v-if="summaryError" class="card" role="alert">
        <text class="muted" style="color: var(--bad)">今日待办刷新失败：{{ summaryError }}</text>
        <text class="dim" style="display: block; margin-top: 8rpx">这不代表今日奖励已领完，请重试或直接进入签到 / 邮件。</text>
        <text class="link" role="button" tabindex="0" @click="reloadSummary" @keydown.enter="reloadSummary" @keydown.space.prevent="reloadSummary">重试 →</text>
      </view>
      <view class="card endgame-card">
        <text class="card-title">快捷入口</text>
        <button class="btn-primary" role="button" tabindex="0" aria-label="前往签到/任务" @click="go('/subPackages/extra/pages/signin/signin')" @keydown.enter="go('/subPackages/extra/pages/signin/signin')" @keydown.space.prevent="go('/subPackages/extra/pages/signin/signin')">前往签到/任务</button>
        <button class="btn-primary" role="button" tabindex="0" aria-label="打开邮件" @click="go('/subPackages/extra/pages/mail/mail')" @keydown.enter="go('/subPackages/extra/pages/mail/mail')" @keydown.space.prevent="go('/subPackages/extra/pages/mail/mail')">打开邮件</button>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { track } from '@/utils/telemetry'
import * as api from '@/api/client'
import { useGameStore } from '@/store/game'

const store = useGameStore()
const SIGNIN_PATH = '/subPackages/extra/pages/signin/signin'
const MAIL_PATH = '/subPackages/extra/pages/mail/mail'
const loading = ref(true)
/** 汇总接口失败原因；非空时「0 项待领 / 已清空」不可信，给明确重试。 */
const summaryError = ref('')
/** 部分接口失败时列出失败来源，避免把「没拉到」显示成「已领完」。 */
const failedItems = ref<string[]>([])
const signIn = ref<api.SignInStatus>({ claimed_count: 0, signed_today: false, can_sign: false })
const claimableTasks = ref(0)
const unclaimedMails = ref(0)
const offlineCoin = ref(0)
const pendingTotal = computed(() =>
  (signIn.value.can_sign ? 1 : 0) + claimableTasks.value + unclaimedMails.value + (offlineCoin.value > 0 ? 1 : 0),
)

const todoRows = computed(() => {
  const failed = new Set(failedItems.value)
  const signinFailed = failed.has('签到')
  const tasksFailed = failed.has('每日任务') || failed.has('周常任务') || failed.has('成就') || failed.has('赛季任务')
  const mailFailed = failed.has('奖励邮件')
  const offlineFailed = failed.has('离线收益')
  return [
    {
      key: 'signin',
      title: '每日签到',
      detail: signinFailed
        ? '签到状态加载失败，点击重试'
        : signIn.value.signed_today
          ? `本周期已签 ${signIn.value.claimed_count} 天`
          : '领取今日签到奖励',
      badge: signinFailed ? '加载失败' : signIn.value.can_sign ? '可签到' : '已完成',
      done: !signinFailed && !signIn.value.can_sign,
      failed: signinFailed,
      path: SIGNIN_PATH,
      action: signinFailed ? '重试刷新' : signIn.value.can_sign ? '前往签到' : '查看签到日历',
    },
    {
      key: 'tasks',
      title: '每日 / 周常任务',
      detail: tasksFailed
        ? '任务数据加载失败，点击重试'
        : claimableTasks.value
          ? `${claimableTasks.value} 项任务奖励可领`
          : '查看任务进度与成就',
      badge: tasksFailed ? '加载失败' : claimableTasks.value ? `${claimableTasks.value} 项可领` : '已清空',
      done: !tasksFailed && claimableTasks.value === 0,
      failed: tasksFailed,
      path: SIGNIN_PATH,
      action: tasksFailed ? '重试刷新' : '前往任务',
    },
    {
      key: 'mail',
      title: '奖励邮件',
      detail: mailFailed
        ? '邮件数据加载失败，点击重试'
        : unclaimedMails.value
          ? `${unclaimedMails.value} 封邮件含待领奖励`
          : '每日补给与周常宝箱',
      badge: mailFailed ? '加载失败' : unclaimedMails.value ? `${unclaimedMails.value} 封待领` : '已领完',
      done: !mailFailed && unclaimedMails.value === 0,
      failed: mailFailed,
      path: MAIL_PATH,
      action: mailFailed ? '重试刷新' : '打开邮件',
    },
    {
      key: 'offline',
      title: '离线收益',
      detail: offlineFailed
        ? '离线收益加载失败，点击重试'
        : offlineCoin.value > 0
          ? `挂机积累 ${offlineCoin.value} 金币待领取`
          : '暂无待领离线金币',
      badge: offlineFailed ? '加载失败' : offlineCoin.value > 0 ? `${offlineCoin.value} 金可领` : '已领完',
      done: !offlineFailed && offlineCoin.value <= 0,
      failed: offlineFailed,
      path: SIGNIN_PATH,
      action: offlineFailed ? '重试刷新' : '前往领取离线收益',
    },
  ]
})

const advice = computed(() => {
  if (signIn.value.can_sign) {
    return { conclusion: '今天的签到奖励还没领，顺手把今日补给收下。', cta: '去签到 →', path: SIGNIN_PATH, retry: false }
  }
  if (unclaimedMails.value) {
    return { conclusion: `邮箱里有 ${unclaimedMails.value} 封奖励邮件待领取。`, cta: '打开邮件 →', path: MAIL_PATH, retry: false }
  }
  if (claimableTasks.value) {
    return { conclusion: `有 ${claimableTasks.value} 项任务奖励可领。`, cta: '去领任务 →', path: SIGNIN_PATH, retry: false }
  }
  if (offlineCoin.value > 0) {
    return { conclusion: `还有 ${offlineCoin.value} 金币离线收益待领取。`, cta: '去领离线收益 →', path: SIGNIN_PATH, retry: false }
  }
  if (failedItems.value.length) {
    return { conclusion: '部分数据未加载成功，先重试刷新再确认今日奖励是否领完。', cta: '重试刷新 →', path: '', retry: true }
  }
  return { conclusion: '今日奖励已全部收齐，去关卡推进下一场战斗吧。', cta: '去打一局 →', path: '/pages/stage/stage', retry: false }
})

function onAdviceClick(): void {
  if (advice.value.retry) {
    reloadSummary()
    return
  }
  go(advice.value.path)
}

function onTodoClick(row: { failed: boolean; path: string }): void {
  if (row.failed) {
    reloadSummary()
    return
  }
  go(row.path)
}

/** 平台永不回调 complete/fail 时的安全超时，避免入口永久锁死。 */
const NAV_SAFETY_TIMEOUT_MS = 10_000

/**
 * 导航守卫：以 navigateTo 的 complete/fail 复位（不是固定窗口）。
 * 慢网分包下载期间 navBusy 一直为 true，连点不会叠页；
 * 失败时给可见提示，卸载后迟到的回调不再生效。
 */
const navBusy = ref(false)
let navSafetyTimer: ReturnType<typeof setTimeout> | null = null
let disposed = false

function releaseNav(): void {
  if (navSafetyTimer) {
    clearTimeout(navSafetyTimer)
    navSafetyTimer = null
  }
  navBusy.value = false
}

function go(path: string): void {
  if (navBusy.value) return
  navBusy.value = true
  uni.navigateTo({
    url: path,
    fail: () => {
      if (disposed) return
      uni.showToast({ title: '页面加载失败，请检查网络后重试', icon: 'none' })
      releaseNav()
    },
    complete: () => {
      if (disposed) return
      releaseNav()
    },
  })
  if (navSafetyTimer) clearTimeout(navSafetyTimer)
  navSafetyTimer = setTimeout(releaseNav, NAV_SAFETY_TIMEOUT_MS)
}

onMounted(() => {
  track('page_view', { page: 'endgame' })
  void loadSummary()
})

function reloadSummary(): void {
  void loadSummary()
}

async function loadSummary(): Promise<void> {
  summaryError.value = ''
  if (!store.loggedIn) {
    try {
      await store.login()
    } catch {
      loading.value = false
      summaryError.value = '登录失败，请检查网络后重试'
      return
    }
  }
  const [status, daily, weekly, achievement, season, mails, offline] = await Promise.all([
    api.fetchSignInStatus().catch(() => null),
    api.fetchTasks('daily').catch(() => null),
    api.fetchTasks('weekly').catch(() => null),
    api.fetchTasks('achievement').catch(() => null),
    api.fetchTasks('season').catch(() => null),
    api.fetchMails().catch(() => null),
    api.offlineRewardStatus().catch(() => null),
  ])
  const failed: string[] = []
  if (!status) failed.push('签到')
  if (!daily) failed.push('每日任务')
  if (!weekly) failed.push('周常任务')
  if (!achievement) failed.push('成就')
  if (!season) failed.push('赛季任务')
  if (!mails) failed.push('奖励邮件')
  if (!offline) failed.push('离线收益')
  failedItems.value = failed
  if (failed.length === 7) {
    summaryError.value = '汇总数据加载失败，暂不代表今日奖励已领完'
    loading.value = false
    return
  }
  if (status) signIn.value = status
  claimableTasks.value = [daily, weekly, achievement, season].reduce(
    (sum, res) => sum + (res?.items ?? []).filter((t: any) => t.done && !t.claimed).length,
    0,
  )
  unclaimedMails.value = (mails?.items ?? []).filter((m) => !m.claimed).length
  offlineCoin.value = offline?.coin ?? 0
  loading.value = false
}

onUnmounted(() => {
  disposed = true
  if (navSafetyTimer) {
    clearTimeout(navSafetyTimer)
    navSafetyTimer = null
  }
})
</script>

<style scoped>
.endgame-card { display: flex; flex-direction: column; gap: 16rpx; }
.todo-row { display: flex; flex-direction: row; align-items: center; gap: 16rpx; padding: 18rpx 0; border-bottom: 1rpx solid var(--border-soft, var(--border)); }
.todo-row:last-child { border-bottom: none; }
.todo-row.done { opacity: 0.72; }
.todo-icon { flex-shrink: 0; width: 44rpx; height: 44rpx; border-radius: 50%; display: flex; align-items: center; justify-content: center; background: var(--fire-soft); color: var(--fire); font-size: 24rpx; font-weight: 700; }
.todo-row.done .todo-icon { background: var(--panel-3); color: var(--ok); }
.todo-row.failed .todo-icon { background: var(--panel-3); color: var(--bad); }
.todo-title { font-size: 28rpx; font-weight: 600; }
.todo-badge { flex-shrink: 0; font-size: 22rpx; padding: 4rpx 14rpx; border-radius: 999rpx; background: var(--fire-soft); color: var(--fire); }
.todo-badge.off { background: var(--panel-3); color: var(--muted); }
</style>