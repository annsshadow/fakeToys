<template>
  <view class="card empty-block load-error-card pct-card pct-empty pct-h5-error" role="alert">
    <view class="pct-h5-error__glyph" aria-hidden="true">!</view>
    <text class="card-title pct-h5-error__title">{{ title }}</text>
    <text v-if="message" class="muted load-error-msg pct-h5-error__desc">{{ message }}</text>
    <text
      class="load-error-retry"
      role="button"
      aria-label="重试加载"
      tabindex="0"
      @click="emit('retry')"
      @keydown.enter="emit('retry')"
      @keydown.space.prevent="emit('retry')"
    >重试 →</text>
  </view>
</template>

<script setup lang="ts">
/**
 * 列表加载失败的统一错误卡（t971）。
 *
 * 三页（邮件 / 公告 / 商城）此前都只有一行失败文案，没有重试入口：
 * 用户只能退出页面再进来。这里统一成「角色 alert + 可聚焦的重试按钮」，
 * 视觉沿用各页已有的 `.card` / `.empty-block`，不改版式。
 *
 * 重试期间由页面自己把 loading 置真（错误卡被 v-if 的加载分支替换），
 * 所以不需要在组件里再做在途互斥。
 */
withDefaults(defineProps<{ title?: string; message?: string }>(), {
  title: '加载失败',
  message: '',
})
const emit = defineEmits<{ (e: 'retry'): void }>()
</script>

<style scoped>
.pct-h5-error {
  padding: 40rpx 40rpx;
  gap: 24rpx;
}
.pct-h5-error__glyph {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 80rpx;
  height: 80rpx;
  border-radius: var(--pct-radius-full);
  background: var(--pct-danger-fill);
  color: var(--pct-on-danger);
  font-size: var(--pct-fs-lg);
  font-weight: 700;
}
.pct-h5-error__title {
  font-size: var(--pct-fs-md);
  font-weight: 600;
  color: var(--pct-text-primary);
}
.pct-h5-error__desc {
  font-size: var(--pct-fs-sm);
  color: var(--pct-text-secondary);
}
.load-error-msg {
  display: block;
  margin-top: 8rpx;
}
.load-error-retry {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  margin-top: 16rpx;
  padding: 0 20rpx;
  border-radius: var(--pct-radius-sm);
  background: var(--pct-accent-soft);
  color: var(--pct-accent-ink);
  font-weight: 600;
}
</style>
