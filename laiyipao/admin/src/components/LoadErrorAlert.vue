<script setup lang="ts">
/**
 * 加载失败提示条（三态一致性的「错误态」）。
 *
 * 背景：多数列表页此前只在 catch 里弹一次 toast。toast 几秒后消失，
 * 页面剩下的仍是「暂无数据」空态 —— 运营分不清「真的没有」与
 * 「根本没拉到」。这里把错误态做成**持久、可重试**的统一形态，
 * 并保留旧数据（表格不清空），只在顶部标注这次刷新失败。
 */
defineProps<{
  /** 错误信息；空串表示当前没有错误，不渲染。 */
  error: string
  /** 哪个区块失败（拼进标题），如「用户列表」。 */
  what?: string
}>()

defineEmits<{ retry: [] }>()
</script>

<template>
  <div
    v-if="error"
    class="pct-error-state load-error"
    role="alert"
  >
    <div class="pct-error-state__glyph pct-error-state__glyph--danger" aria-hidden="true">!</div>
    <div class="pct-error-state__title">{{ `${what ?? '数据'}加载失败：${error}` }}</div>
    <p class="pct-error-state__desc">请检查服务状态后重试，已加载的数据仍保留在当前页面。</p>
    <div class="pct-error-state__actions">
      <el-button size="small" aria-label="重试加载" @click="$emit('retry')">重试</el-button>
    </div>
  </div>
</template>

<style scoped>
.load-error {
  margin: 0 0 var(--pct-space-4);
}
</style>
