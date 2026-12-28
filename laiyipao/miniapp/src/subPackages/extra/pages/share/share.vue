<template>
  <view class="page-root">
    <view class="pad safe-bottom">
      <view class="card" role="status" aria-busy="true" aria-label="数据加载中">
        <text class="muted">正在打开分享…</text>
        <view class="skeleton-row">
          <view class="skeleton-bar" style="width: 58%" />
        </view>
      </view>
    </view>
  </view>
</template>

<script setup lang="ts">
/**
 * 旧分享链接兼容壳（t888）。
 *
 * t881 把落地页从本路径迁到 `/subPackages/share/pages/share/share`。
 * 分享卡片有 30 天 TTL，旧卡片在这段时间内仍会打开本地址；这里不复制
 * 落地页逻辑，只把 query 原样转给新页面，保证老卡片不 404。
 */
import { onLoad } from '@dcloudio/uni-app'
import { buildShareLegacyRedirect } from './shareRedirect'

onLoad((query?: Record<string, string>) => {
  uni.redirectTo({
    url: buildShareLegacyRedirect(query),
    fail: () => {
      uni.showToast({ title: '分享页打开失败，请稍后重试', icon: 'none' })
    },
  })
})
</script>

<style scoped>
</style>
