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
  <el-alert
    v-if="error"
    class="load-error"
    type="error"
    :closable="false"
    show-icon
    :title="`${what ?? '数据'}加载失败：${error}`"
  >
    <template #default>
      <el-button size="small" @click="$emit('retry')">重试</el-button>
    </template>
  </el-alert>
</template>

<style scoped>
.load-error {
  margin-bottom: 10px;
}
</style>
