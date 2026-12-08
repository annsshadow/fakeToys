<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<!-- R298 标准管理页页头：标题 + 副标题 + 右侧主操作插槽（新建/导出等） -->
<template>
  <div class="admin-page-header page-shell">
    <div v-if="!hidePageTitle" class="admin-page-heading">
      <h2 class="admin-page-title o2-brand">{{ title }}</h2>
      <p v-if="subtitle" class="admin-page-subtitle">{{ subtitle }}</p>
    </div>
    <div class="admin-page-actions">
      <slot name="actions" />
    </div>
  </div>
</template>

<script setup lang="ts">
import { inject } from 'vue'
import { ADMIN_HIDE_PAGE_TITLE } from './adminInjection'

defineProps<{
  title: string
  subtitle?: string
}>()

// R300：AdminLayout 提供该开关；子页 inject 后置 true 隐藏标题/副标题，保留 actions 插槽。
const hidePageTitle = inject(ADMIN_HIDE_PAGE_TITLE, undefined)
</script>

<style scoped>
.admin-page-header.page-shell {
  background: var(--surface);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-lg);
  padding: var(--space-4) var(--space-6);
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
  margin-bottom: var(--space-4);
}

.admin-page-title.o2-brand {
  background: var(--brand);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
  margin: 0;
  font-size: 18px;
  font-weight: 600;
  color: var(--ink);
}

.admin-page-subtitle {
  margin: var(--space-1) 0 0;
  font-size: 13px;
  color: var(--ink-secondary);
}

.admin-page-actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
}
</style>
