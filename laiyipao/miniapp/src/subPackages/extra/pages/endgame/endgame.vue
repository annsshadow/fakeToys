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
import { onMounted } from 'vue'
import { track } from '@/utils/telemetry'

function go(path: string): void {
  uni.navigateTo({ url: path })
}

onMounted(() => {
  track('page_view', { page: 'endgame' })
})
</script>

<style scoped>
.endgame-page { padding: 24rpx; display: flex; flex-direction: column; gap: 16rpx; }
.endgame-card { display: flex; flex-direction: column; gap: 12rpx; }
.endgame-title { font-size: 30rpx; font-weight: 600; }
</style>
