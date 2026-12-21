<script setup lang="ts">
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 深分页封顶提示（t964）。
 *
 * 后端拒绝 offset > 25,000（400，早于 DB），前端用 cappedTotal 把页码只排到
 * 「最后一页起点仍合法」——于是 total 很大时「下一页」自然禁用，可用户
 * 看不到**为什么**翻不下去，会以为更早的数据丢了。
 *
 * 这里在 isCapped(total, pageSize) 为真时给出一行中文说明，引导用筛选缩小范围。
 * 不做新分页器（超出最小面），只在既有分页旁补一句解释。
 */
import { computed } from 'vue'
import { isCapped } from '@/utils/offsetPager'

const props = defineProps<{
  /** 后端返回的真实总数（未封顶）。 */
  total: number
  /** 该列表的页大小，与 cappedTotal 的第二参数同口径。 */
  pageSize: number
}>()

const capped = computed(() => isCapped(props.total, props.pageSize))
</script>

<template>
  <div v-if="capped" class="offset-cap-hint" role="status">
    数据过多，仅能浏览前 25000 条，请用筛选缩小范围。
  </div>
</template>

<style scoped>
/* 与 LevelsView 的 .truncation-hint 同款告警色，保持后台 UI 口径一致。 */
.offset-cap-hint {
  color: var(--el-text-color-secondary);
  background: var(--el-color-warning-light-9);
  border: 1px solid var(--el-color-warning-light-7);
  border-radius: 4px;
  padding: 4px 10px;
  font-size: 12px;
}
</style>
