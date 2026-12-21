<template>
  <view class="card empty-block load-error-card" role="alert">
    <text class="empty-glyph">📡</text>
    <text class="card-title">{{ title }}</text>
    <text v-if="message" class="muted load-error-msg">{{ message }}</text>
    <text
      class="load-error-retry"
      role="button"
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
.load-error-msg {
  display: block;
  margin-top: 8rpx;
}
.load-error-retry {
  display: inline-block;
  margin-top: 16rpx;
  color: var(--accent);
  font-weight: 600;
}
</style>
