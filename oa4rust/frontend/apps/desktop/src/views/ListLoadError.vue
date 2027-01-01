<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div v-if="mode === 'empty'" class="list-error-empty pct-error-state" role="alert" aria-live="assertive">
    <div class="list-error-icon" aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="12" cy="12" r="9" />
        <path d="M12 8v5" />
        <path d="M12 16h.01" />
      </svg>
    </div>
    <p class="list-error-text">{{ message }}</p>
    <button type="button" class="list-error-retry" aria-label="重试加载" @click="emit('retry')">重试</button>
  </div>
  <div v-else class="list-error-banner" role="alert" aria-live="assertive">
    <span class="list-error-text">{{ message }}</span>
    <button type="button" class="list-error-retry" aria-label="重试加载" @click="emit('retry')">重试</button>
  </div>
</template>

<script setup lang="ts">
defineProps<{
  /** 失败文案（来自 useListError 的 loadError）。 */
  message: string
  /** empty = 首屏失败的空态位；banner = 已有旧数据时的顶部横幅。 */
  mode: 'empty' | 'banner'
}>()

const emit = defineEmits<{ retry: [] }>()
</script>

<style scoped>
.list-error-empty {
  width: min(520px, 100%);
  margin: 0 auto;
  padding: var(--pct-space-8);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--pct-space-3);
  text-align: center;
  border-radius: var(--pct-radius-lg);
  border: 1px solid var(--pct-border-hairline);
  background: var(--pct-surface-solid);
  color: var(--pct-text-secondary);
}
.list-error-icon {
  width: var(--pct-control-lg);
  height: var(--pct-control-lg);
  display: grid;
  place-items: center;
  border-radius: var(--pct-radius-md);
  background: var(--pct-danger-soft);
  color: var(--pct-danger-fill);
}
.list-error-icon svg {
  width: var(--pct-space-5);
  height: var(--pct-space-5);
}
.list-error-text {
  color: var(--pct-danger, var(--color-danger));
  margin: 0;
  font-size: var(--pct-fs-sm);
  line-height: 1.5;
  word-break: break-word;
}
.list-error-retry {
  min-height: var(--pct-control-lg);
  padding: 0 var(--pct-space-4);
  border-radius: var(--pct-radius-sm);
  border: 1px solid var(--pct-border-control);
  background: transparent;
  color: var(--pct-text-primary);
  font-size: var(--pct-fs-sm);
  cursor: pointer;
}
.list-error-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--pct-space-3);
  padding: var(--pct-space-4);
  margin-bottom: var(--pct-space-4);
  background: var(--pct-surface-solid);
  border: 1px solid var(--pct-border-hairline);
  border-radius: var(--pct-radius-md);
}
.list-error-banner .list-error-text {
  margin: 0;
}
</style>
