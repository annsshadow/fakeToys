<template>
  <view class="page-root mail-page">
    <text class="o2-title">邮件</text>
    <text v-if="loading" class="muted">加载中…</text>
    <LoadErrorCard
      v-else-if="loadFailed"
      title="邮件加载失败"
      :message="loadError || '请稍后重试。'"
      @retry="loadMails"
    />
    <text v-else-if="items.length === 0" class="muted">暂无邮件。</text>
    <view v-for="m in items" :key="m.id" class="card mail-card">
      <text class="mail-title">{{ m.title }}</text>
      <text class="mail-period">{{ periodName(m.period) }}</text>
      <text class="mail-body">{{ m.body }}</text>
      <text class="mail-reward">{{ rewardLabel(m.reward_json) }}</text>
      <text v-if="claimErrors[m.id]" class="mail-error" role="alert">{{ claimErrors[m.id] }}</text>
      <button class="btn-primary" role="button" tabindex="0" :aria-label="m.claimed ? '已领取' : claimingIds.has(m.id) ? '领取中' : '领取奖励'" :aria-disabled="m.claimed || claimingIds.has(m.id)" :disabled="m.claimed || claimingIds.has(m.id)" @click="claim(m.id)" @keydown.enter="claim(m.id)" @keydown.space.prevent="claim(m.id)">
        {{ m.claimed ? '已领取' : claimingIds.has(m.id) ? '领取中…' : '领取' }}
      </button>
    </view>
  </view>
</template>

<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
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
// 在途领取按邮件 id 独立记录：只用一个「当前 id」时，先点 A 再点 B 会把 A
// 的按钮重新解锁（可重复发请求），B 先回来还会把仍在途的 A 的状态清掉。
const claimingIds = reactive(new Set<number>())
// 领取失败原因按邮件 id 上屏；重试时清除，成功后不残留。
const claimErrors = reactive<Record<number, string>>({})

async function claim(id: number): Promise<void> {
  const item = items.value.find((m) => m.id === id)
  if (!item || item.claimed || claimingIds.has(id)) return
  claimingIds.add(id)
  delete claimErrors[id]
  try {
    const res = await api.claimMail(id)
    item.claimed = true
    // 服务端已按 reward_json 原子入账（coin/gem/energy/keys），同步客户端钱包，
    // 否则结算「再来一局」等体力门禁仍读旧余额而误报体力不足。
    await store.refreshWallet()
    const reward = res.reward ?? {}
    // C15 参与率观测复用白名单 signin 事件；不修改 C13 事件表或属性白名单。
    track('signin', { day_index: Number(Object.values(reward)[0] ?? 0) || 1 })
  } catch (e) {
    // 领取失败保持按钮可用以便重试；原因必须如实告诉玩家，不能静默吞掉。
    claimErrors[id] = `领取失败：${(e as Error)?.message || '请稍后重试'}`
  } finally {
    claimingIds.delete(id)
  }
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
.mail-page { padding: 24rpx; }
.mail-card { margin-bottom: 16rpx; display: flex; flex-direction: column; gap: 8rpx; }
.mail-title { font-size: 30rpx; font-weight: 600; }
.mail-period { font-size: 22rpx; color: var(--muted); }
.mail-body { font-size: 26rpx; }
.mail-reward { font-size: 24rpx; color: var(--accent); }
.mail-error { font-size: 24rpx; color: var(--bad); }
</style>
