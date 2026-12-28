<template>
  <view class="page-root">
    <view class="pad safe-bottom">
      <view class="section-kicker r5-section r5-enter">
        <text class="section-kicker-cn">奖励邮件</text>
        <text class="section-kicker-en">SUPPLY MAIL · RULE ENGINE</text>
        <text class="r3-ai-badge">AI</text>
      </view>
      <view v-if="!loading && !loadFailed" class="r3-kpi r5-enter">
        <view class="r3-kpi-main">
          <text class="r3-kpi-num">{{ unclaimedCount }} 封待领</text>
          <text class="r3-kpi-label">共 {{ items.length }} 封 · 已领取 {{ items.length - unclaimedCount }} 封</text>
          <text class="r3-kpi-sub">每日补给与周常宝箱按自然日 / 自然周发放，领取后即时入账</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ unclaimedCount ? (claimProgress + '%') : '100%' }}</text>
          <text class="r3-kpi-label">领取进度</text>
        </view>
        <view class="r3-kpi-cell">
          <text class="r3-kpi-num">{{ periodCounts.daily }}/{{ periodCounts.weekly }}</text>
          <text class="r3-kpi-label">每日 / 每周</text>
        </view>
      </view>
      <view v-if="!loading && !loadFailed" class="r3-ai r5-enter">
        <view class="r3-ai-head">
          <text class="r3-ai-badge">AI</text>
          <text class="r3-ai-title">AI 领取提醒</text>
          <text class="r3-ai-engine">规则引擎</text>
        </view>
        <text class="r3-ai-conclusion">{{ mailAdvice.conclusion }}</text>
        <text class="r3-ai-basis">依据：邮件列表 · 当前待领奖励 · 更新于本次进入</text>
        <text
          v-if="unclaimedCount > 1"
          class="r3-ai-cta"
          role="button"
          tabindex="0"
          :aria-disabled="claimingIds.size > 0 ? 'true' : 'false'"
          @click="claimAll"
          @keydown.enter="claimAll"
          @keydown.space.prevent="claimAll"
        >{{ claimingIds.size ? '批量领取中…' : `一键领取全部 ${unclaimedCount} 封 →` }}</text>
        <text
          v-else
          class="r3-ai-cta"
          role="button"
          tabindex="0"
          @click="goSignin"
          @keydown.enter="goSignin"
          @keydown.space.prevent="goSignin"
        >去签到与任务 →</text>
      </view>
      <view v-if="loading" class="card" role="status" aria-busy="true" aria-label="数据加载中">
        <text class="muted">加载中…</text>
        <view v-for="n in 3" :key="n" class="skeleton-row">
          <view class="skeleton-bar" style="width: 46%" />
          <view class="skeleton-bar" style="width: 24%; margin-left: auto" />
        </view>
      </view>
    <LoadErrorCard
      v-else-if="loadFailed"
      title="邮件加载失败"
      :message="loadError || '请稍后重试。'"
      @retry="loadMails"
    />
    <view v-else-if="items.length === 0" class="r3-empty" aria-live="polite" role="status">
      <view class="r3-empty-slot">AI</view>
      <text class="r3-empty-title">暂无邮件</text>
      <text class="r3-empty-reason">每日补给与周常宝箱会在对应周期自动送达；也可以先去签到与任务领奖。</text>
      <text class="r3-empty-action" role="button" tabindex="0" @click="goSignin" @keydown.enter="goSignin" @keydown.space.prevent="goSignin">去签到与任务 →</text>
    </view>
    <template v-else>
      <view class="filter-row r3-filter" aria-label="邮件筛选">
        <view
          v-for="f in FILTERS"
          :key="f.key"
          class="filter-chip r3-chip"
          :class="{ active: filter === f.key }"
          role="button"
          tabindex="0"
          :aria-pressed="filter === f.key"
          :aria-label="f.label"
          @click="filter = f.key"
          @keydown.enter="filter = f.key"
          @keydown.space.prevent="filter = f.key"
        >{{ f.label }}<text v-if="f.key === 'unclaimed' && unclaimedCount" class="mail-badge">{{ unclaimedCount }}</text></view>
      </view>
      <view class="result-count" aria-live="polite" role="status">
        显示 {{ filteredItems.length }} / {{ items.length }} 封
        <text v-if="unclaimedCount" class="link" role="button" tabindex="0" @click="claimAll" @keydown.enter="claimAll" @keydown.space.prevent="claimAll">一键领取</text>
      </view>
      <view v-if="filteredItems.length === 0" class="r3-empty" aria-live="polite" role="status">
        <view class="r3-empty-slot">✉</view>
        <text class="r3-empty-title">{{ filter === 'unclaimed' ? '奖励都领完了' : '该分类下暂无邮件' }}</text>
        <text class="r3-empty-reason">{{ filter === 'unclaimed' ? '当前没有未领取奖励，去签到或打一局继续积累补给吧。' : '切换筛选查看其它邮件。' }}</text>
        <text class="r3-empty-action" role="button" tabindex="0" @click="filter = 'all'" @keydown.enter="filter = 'all'" @keydown.space.prevent="filter = 'all'">查看全部邮件</text>
      </view>
      <view v-for="m in filteredItems" :key="m.id" class="card mail-card" :class="{ claimed: m.claimed }">
        <view class="mail-head">
          <text class="mail-title">{{ m.title }}</text>
          <text class="mail-period">{{ periodName(m.period) }}</text>
        </view>
        <text class="mail-date mono">{{ m.created_at }}</text>
        <text class="mail-body">{{ m.body }}</text>
        <view class="mail-foot">
          <text class="mail-reward">{{ rewardLabel(m.reward_json) }}</text>
          <button
            class="btn btn-mini"
            :class="m.claimed ? 'mail-claimed-btn' : 'btn-primary'"
            role="button"
            tabindex="0"
            :aria-label="m.claimed ? '已领取' : claimingIds.has(m.id) ? '领取中' : '领取奖励'"
            :aria-disabled="m.claimed || claimingIds.has(m.id) ? 'true' : 'false'"
            :disabled="m.claimed || claimingIds.has(m.id)"
            @click="claim(m.id)"
            @keydown.enter="claim(m.id)"
            @keydown.space.prevent="claim(m.id)"
          >
            {{ m.claimed ? '已领取' : claimingIds.has(m.id) ? '领取中…' : '领取' }}
          </button>
        </view>
        <text v-if="claimErrors[m.id]" class="mail-error" role="alert">{{ claimErrors[m.id] }}</text>
      </view>
    </template>
    </view>
  </view>
</template>

<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import * as api from '@/api/client'
import type { MailItem } from '@/api/client'
import LoadErrorCard from '@/components/LoadErrorCard.vue'
import { rewardLabel, periodName } from '@/utils/labels'
import { track } from '@/utils/telemetry'
import { useGameStore } from '@/store/game'

const store = useGameStore()
const items = ref<MailItem[]>([])
const loading = ref(false)
const loadFailed = ref(false)
/** 列表拉取失败原因；点重试时清空，成功后不残留。 */
const loadError = ref('')
const FILTERS = [
  { key: 'all', label: '全部' },
  { key: 'unclaimed', label: '待领取' },
  { key: 'daily', label: '每日' },
  { key: 'weekly', label: '每周' },
  { key: 'onetime', label: '一次性' },
] as const
type MailFilter = (typeof FILTERS)[number]['key']
const filter = ref<MailFilter>('all')

const unclaimedItems = computed(() => items.value.filter((m) => !m.claimed))
const unclaimedCount = computed(() => unclaimedItems.value.length)
const claimProgress = computed(() =>
  items.value.length ? Math.round((1 - unclaimedCount.value / items.value.length) * 100) : 100,
)
const periodCounts = computed(() => ({
  daily: items.value.filter((m) => m.period === 'daily').length,
  weekly: items.value.filter((m) => m.period === 'weekly').length,
}))
const filteredItems = computed(() => {
  if (filter.value === 'all') return items.value
  if (filter.value === 'unclaimed') return unclaimedItems.value
  return items.value.filter((m) => m.period === filter.value)
})
const mailAdvice = computed(() => {
  if (unclaimedCount.value > 1) {
    return { conclusion: `有 ${unclaimedCount.value} 封邮件奖励待领取，可一键全部入账。` }
  }
  if (unclaimedCount.value === 1) {
    return { conclusion: `还有 1 封「${unclaimedItems.value[0]!.title}」奖励待领取。` }
  }
  return { conclusion: '邮件奖励已全部领取，去签到与任务看看还有没有可领补给。' }
})
// 在途领取按邮件 id 独立记录：只用一个「当前 id」时，先点 A 再点 B 会把 A
// 的按钮重新解锁（可重复发请求），B 先回来还会把仍在途的 A 的状态清掉。
const claimingIds = reactive(new Set<number>())
// 领取失败原因按邮件 id 上屏；重试时清除，成功后不残留。
const claimErrors = reactive<Record<number, string>>({})

async function refreshWalletQuiet(): Promise<void> {
  // 一次批量领取可能入账多封，钱包只刷一次；失败不覆盖奖励已到账的事实。
  try {
    await store.refreshWallet()
  } catch {
    /* 钱包刷新失败不吞掉领取成功，下次进入/结算会重新同步 */
  }
}

function goSignin(): void {
  uni.navigateTo({
    url: '/subPackages/extra/pages/signin/signin',
    fail: () => {
      uni.showToast({ title: '页面加载失败，请检查网络后重试', icon: 'none' })
    },
  })
}

async function claim(id: number): Promise<void> {
  const item = items.value.find((m) => m.id === id)
  if (!item || item.claimed || claimingIds.has(id)) return
  claimingIds.add(id)
  delete claimErrors[id]
  try {
    await api.claimMail(id)
    item.claimed = true
    // 服务端已按 reward_json 原子入账（coin/gem/energy/keys），同步客户端钱包，
    // 否则结算「再来一局」等体力门禁仍读旧余额而误报体力不足。
    await refreshWalletQuiet()
    const reward = rewardLabel(item.reward_json)
    // C15 参与率观测复用白名单 signin 事件；不修改 C13 事件表或属性白名单。
    track('signin', { day_index: Number(item.id) || 1 })
    uni.showToast({ title: `已领取 ${reward}`, icon: 'none' })
  } catch (e) {
    // 领取失败保持按钮可用以便重试；原因必须如实告诉玩家，不能静默吞掉。
    claimErrors[id] = `领取失败：${(e as Error)?.message || '请稍后重试'}`
  } finally {
    claimingIds.delete(id)
  }
}

async function claimAll(): Promise<void> {
  if (claimingIds.size > 0) return
  const targets = unclaimedItems.value.filter((m) => !claimErrors[m.id])
  if (!targets.length) return
  await Promise.all(targets.map((m) => claim(m.id)))
}

async function loadMails(): Promise<void> {
  loading.value = true
  loadFailed.value = false
  loadError.value = ''
  try {
    const res = await api.fetchMails()
    items.value = res.items ?? []
    track('page_view', { page: 'mail' })
  } catch (e) {
    loadFailed.value = true
    loadError.value = (e as Error)?.message || ''
  } finally {
    loading.value = false
  }
}

onMounted(loadMails)
</script>

<style scoped>
.mail-card { margin-bottom: 16rpx; display: flex; flex-direction: column; gap: 10rpx; border-left: 6rpx solid var(--fire); }
.mail-card.claimed { border-left-color: var(--border); opacity: 0.78; }
.mail-head { display: flex; flex-direction: row; align-items: center; justify-content: space-between; gap: 12rpx; }
.mail-title { font-size: 30rpx; font-weight: 600; flex: 1; min-width: 0; }
.mail-period { flex-shrink: 0; font-size: 20rpx; padding: 4rpx 12rpx; border-radius: 999rpx; color: var(--accent-ink); background: var(--accent-soft); }
.mail-date { font-size: 20rpx; color: var(--dim); }
.mail-body { font-size: 26rpx; }
.mail-foot { display: flex; flex-direction: row; align-items: center; justify-content: space-between; gap: 12rpx; margin-top: 4rpx; }
.mail-reward { font-size: 24rpx; color: var(--ok); font-weight: 600; }
.mail-claimed-btn { color: var(--muted); }
.mail-error { font-size: 24rpx; color: var(--bad); }
.mail-badge { margin-left: 6rpx; min-width: 28rpx; text-align: center; border-radius: 999rpx; background: var(--fire); color: #fff; font-size: 18rpx; }
.result-count { display: flex; justify-content: space-between; align-items: center; margin: 8rpx 0; font-size: 22rpx; color: var(--muted); }
.filter-row { margin-bottom: 8rpx; }
</style>
