<template>
  <view class="page-root endgame-page">
    <text class="o2-title">终局与日常</text>
    <text class="muted">每日/周常用现有任务与签到入口完成；邮件用于领取日常/周常发放。</text>
    <view class="card endgame-card">
      <text class="endgame-title">每日 / 周常</text>
      <text class="muted">任务 scope 由服务端按 Asia/Shanghai 自然日与周自动重置，复用「签到」页的任务列表。</text>
      <button class="btn-primary" role="button" tabindex="0" aria-label="前往签到/任务" @click="go('/subPackages/extra/pages/signin/signin')" @keydown.enter="go('/subPackages/extra/pages/signin/signin')" @keydown.space.prevent="go('/subPackages/extra/pages/signin/signin')">前往签到/任务</button>
    </view>
    <view class="card endgame-card">
      <text class="endgame-title">邮件</text>
      <text class="muted">领取每日/周常奖励邮件。</text>
      <button class="btn-primary" role="button" tabindex="0" aria-label="打开邮件" @click="go('/subPackages/extra/pages/mail/mail')" @keydown.enter="go('/subPackages/extra/pages/mail/mail')" @keydown.space.prevent="go('/subPackages/extra/pages/mail/mail')">打开邮件</button>
    </view>
  </view>
</template>

<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { track } from '@/utils/telemetry'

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
})

onUnmounted(() => {
  disposed = true
  if (navSafetyTimer) {
    clearTimeout(navSafetyTimer)
    navSafetyTimer = null
  }
})
</script>

<style scoped>
.endgame-page { padding: 24rpx; display: flex; flex-direction: column; gap: 16rpx; }
.endgame-card { display: flex; flex-direction: column; gap: 12rpx; }
.endgame-title { font-size: 30rpx; font-weight: 600; }
</style>
