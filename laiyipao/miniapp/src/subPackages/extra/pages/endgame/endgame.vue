<template>
  <view class="page-root endgame-page">
    <text class="o2-title">终局与日常</text>
    <text class="muted">每日/周常用现有任务与签到入口完成；邮件用于领取日常/周常发放。</text>
    <view class="card endgame-card">
      <text class="endgame-title">每日 / 周常</text>
      <text class="muted">任务 scope 由服务端按 Asia/Shanghai 自然日与周自动重置，复用「签到」页的任务列表。</text>
      <button class="btn-primary" @click="go('/subPackages/extra/pages/signin/signin')">前往签到/任务</button>
    </view>
    <view class="card endgame-card">
      <text class="endgame-title">邮件</text>
      <text class="muted">领取每日/周常奖励邮件。</text>
      <button class="btn-primary" @click="go('/subPackages/extra/pages/mail/mail')">打开邮件</button>
    </view>
  </view>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { track } from '@/utils/telemetry'

/**
 * 防连点窗口：与 battle 页同一做法（600ms）。
 * 连点会让 navigateTo 叠两层同一个页面；子包 chunk 下载失败时也不能没反应。
 */
const navBusy = ref(false)
let navBusyTimer: ReturnType<typeof setTimeout> | null = null

function go(path: string): void {
  if (navBusy.value) return
  navBusy.value = true
  uni.navigateTo({
    url: path,
    fail: () => uni.showToast({ title: '页面加载失败，请检查网络后重试', icon: 'none' }),
  })
  if (navBusyTimer) clearTimeout(navBusyTimer)
  navBusyTimer = setTimeout(() => {
    navBusy.value = false
    navBusyTimer = null
  }, 600)
}

onMounted(() => {
  track('page_view', { page: 'endgame' })
})

onUnmounted(() => {
  if (navBusyTimer) clearTimeout(navBusyTimer)
})
</script>

<style scoped>
.endgame-page { padding: 24rpx; display: flex; flex-direction: column; gap: 16rpx; }
.endgame-card { display: flex; flex-direction: column; gap: 12rpx; }
.endgame-title { font-size: 30rpx; font-weight: 600; }
</style>
