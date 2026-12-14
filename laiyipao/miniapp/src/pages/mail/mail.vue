<template>
  <view class="page-root mail-page">
    <text class="o2-title">邮件</text>
    <text v-if="loading" class="muted">加载中…</text>
    <text v-else-if="loadFailed" class="muted">邮件加载失败，请稍后重试。</text>
    <text v-else-if="items.length === 0" class="muted">暂无邮件。</text>
    <view v-for="m in items" :key="m.id" class="card mail-card">
      <text class="mail-title">{{ m.title }}</text>
      <text class="mail-period">{{ m.period }}</text>
      <text class="mail-body">{{ m.body }}</text>
      <text class="mail-reward">{{ rewardLabel(m.reward_json) }}</text>
      <button class="btn-primary" :disabled="m.claimed || claiming === m.id" @click="claim(m.id)">
        {{ m.claimed ? '已领取' : claiming === m.id ? '领取中…' : '领取' }}
      </button>
    </view>
  </view>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue'
import * as api from '@/api/client'
import type { MailItem } from '@/api/client'
import { track } from '@/utils/telemetry'

const items = ref<MailItem[]>([])
const loading = ref(false)
const loadFailed = ref(false)
const claiming = ref<number | null>(null)

function rewardLabel(json: string): string {
  try {
    const raw = JSON.parse(json) as Record<string, number>
    return Object.entries(raw).map(([k, v]) => `${k} ×${v}`).join('，')
  } catch {
    return ''
  }
}

async function claim(id: number): Promise<void> {
  claiming.value = id
  try {
    const res = await api.claimMail(id)
    const reward = res.reward ?? {}
    const item = items.value.find((m) => m.id === id)
    if (item) item.claimed = true
    // C15 参与率观测复用白名单 signin 事件；不修改 C13 事件表或属性白名单。
    track('signin', { day_index: Number(Object.values(reward)[0] ?? 0) || 1 })
    void reward
  } catch {
    // 领取失败保持按钮可用；不发奖、不阻断其他操作。
  } finally {
    claiming.value = null
  }
}

onMounted(async () => {
  loading.value = true
  loadFailed.value = false
  try {
    const res = await api.fetchMails()
    items.value = res.items ?? []
    track('page_view', { page: 'mail' })
  } catch {
    loadFailed.value = true
  } finally {
    loading.value = false
  }
})
</script>

<style scoped>
.mail-page { padding: 24rpx; }
.mail-card { margin-bottom: 16rpx; display: flex; flex-direction: column; gap: 8rpx; }
.mail-title { font-size: 30rpx; font-weight: 600; }
.mail-period { font-size: 22rpx; color: var(--muted); }
.mail-body { font-size: 26rpx; }
.mail-reward { font-size: 24rpx; color: var(--accent); }
</style>
