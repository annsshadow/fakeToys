<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="pct-error-state" role="alert" aria-live="assertive" tabindex="-1">
    <div class="error-icon" aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="12" cy="12" r="9" />
        <path d="M12 8v5" />
        <path d="M12 16h.01" />
      </svg>
    </div>
    <h1 class="error-title">页面未找到</h1>
    <p class="error-desc">你访问的地址不存在或已迁移，请返回工作台继续处理。</p>
    <p v-if="from" class="error-detail">请求路径：{{ from }}</p>
    <div class="error-actions">
      <router-link to="/workbench/today" class="error-primary" aria-label="返回工作台">返回工作台</router-link>
      <button type="button" class="error-secondary" aria-label="重试当前页面" @click="retry">重试</button>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'

const route = useRoute()
const router = useRouter()
const from = computed(() => (typeof route.query.from === 'string' ? route.query.from : ''))

function retry(): void {
  const target = from.value || route.fullPath
  router.replace(target).catch(() => {})
}
</script>
