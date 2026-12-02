<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="message-center ai-page" data-testid="message-center-view">
    <header class="mc-hero ai-panel glass-card">
      <h1>消息中心</h1>
      <p>未读消息与近期通知集中在这一屏，完整会话请到即时通讯。</p>
    </header>

    <div v-if="loadError" class="mc-error-banner" role="alert">
      <span>{{ loadError }}</span>
      <button type="button" class="btn-sm" @click="reload">重新加载</button>
    </div>

    <section class="glass-card unread-section" role="region" aria-label="待阅概览">
      <h2>待阅概览</h2>
      <p class="unread-value">{{ unreadValue ?? '—' }}</p>
      <p class="unread-hint">未读消息条数</p>
      <ul class="notice-digest" aria-label="通知摘要">
        <li v-for="(item, i) in noticeItems" :key="i">{{ item }}</li>
      </ul>
    </section>

    <section class="glass-card list-section" role="region" aria-label="消息列表">
      <h2>消息列表</h2>
      <label class="size-label">
        展示条数
        <select v-model.number="size">
          <option :value="5">5</option>
          <option :value="10">10</option>
          <option :value="20">20</option>
        </select>
      </label>
      <p v-if="messages.isLoading.value" role="status" class="mc-state">加载中…</p>
      <div v-else-if="messages.isError.value" role="alert" class="mc-state"><span>近期消息加载失败，请重试。</span><button type="button" class="btn-sm" @click="reload">重新加载</button></div>
      <p v-else-if="!rows.length" role="status" class="mc-state">暂无近期消息</p>
      <ul v-else class="message-rows">
        <li v-for="(row, i) in rows" :key="i">{{ noticeText(row) }}</li>
      </ul>
    </section>

    <section class="glass-card im-section" role="region" aria-label="去即时通讯">
      <h2>去即时通讯</h2>
      <p>需要回复或查看完整会话时，前往即时通讯。</p>
      <router-link to="/app/im">打开即时通讯 →</router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { workbenchService } from '../../../../packages/apis/src/domainFacades'
import { describeListError } from './listQuery'

const size = ref(20)

const unread = useQuery({
  queryKey: ['r27', 'workbench', 'unread'],
  queryFn: async () => {
    const response: any = await workbenchService.unreadCount()
    return typeof response?.data?.count === 'number' ? response.data.count : null
  },
  staleTime: 15_000,
})
const unreadValue = computed<number | null>(() => unread.data.value ?? null)

const messages = useQuery({
  queryKey: ['r27', 'workbench', 'messages', size],
  queryFn: async () => {
    const response: any = await workbenchService.listRecentMessages(size.value)
    const list = response?.data?.data ?? response?.data ?? []
    return Array.isArray(list) ? list : []
  },
})
const rows = computed<unknown[]>(() => messages.data.value ?? [])

function noticeText(item: unknown): string {
  const row = item as Record<string, unknown>
  return String(row.title ?? row.content ?? row.text ?? row.subject ?? String(row.id ?? ''))
}
const noticeItems = computed(() => rows.value.slice(0, 3).map(noticeText))

const loadError = computed(() => {
  const failed = [unread, messages].find((query) => query.isError.value)
  return failed ? describeListError('消息中心数据加载失败', failed.error.value) : ''
})
const qc = useQueryClient()
function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r27', 'workbench'] })
}
</script>

<style scoped>
.message-center { padding: 20px; max-width: 1180px; margin: 0 auto; }
.mc-hero { padding: 20px 24px; margin-bottom: 18px; }
.mc-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.mc-hero p { margin: 0; opacity: .8; }
.mc-error-banner { display: flex; gap: 12px; padding: 10px 16px; margin-bottom: 16px; border: 1px solid var(--danger, #ef4444); border-radius: 8px; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.unread-value { font-size: 2rem; font-weight: 700; margin: 0; }
.unread-hint, .size-label { opacity: .8; }
.notice-digest, .message-rows { margin: 10px 0 0; padding-left: 20px; }
.mc-state { padding: 12px; opacity: .8; }
.message-rows li { padding: 6px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
</style>
