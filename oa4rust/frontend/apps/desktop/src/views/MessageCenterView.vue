<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="message-center page-shell" data-testid="message-center-view">
    <PageHeader title="消息中心" subtitle="未读消息与近期消息集中在这一屏。">
      <template #actions><button type="button" class="o2-btn o2-btn--sm" @click="reload">重新加载</button></template>
    </PageHeader>
    <div v-if="loadError" class="mc-error-banner" role="alert">{{ loadError }}</div>
    <div v-if="markReadError" class="mc-error-banner" role="alert">{{ markReadError }}</div>
    <NoticeBar tone="info" text="消息来自即时消息只读端点，正文与发送人按真实字段展示" />
    <section class="o2-card unread-section" role="region" aria-label="待阅概览">
      <div class="o2-panel-head"><h2>待阅概览</h2><span class="o2-panel-head__meta">未读 {{ unreadValue ?? '—' }} 条</span></div>
      <ul class="o2-list notice-digest" aria-label="近期消息">
        <li v-for="(item, i) in noticeItems" :key="i" class="o2-list-row"><div class="o2-row-main"><span class="o2-row-title">{{ item.content }}</span></div><div class="o2-row-sub"><span>{{ item.sender ?? '—' }}</span><span>{{ item.createTime ?? '—' }}</span></div></li>
      </ul>
    </section>
    <section class="o2-card list-section" role="region" aria-label="消息列表">
      <div class="o2-panel-head">
        <h2>近期消息</h2>
        <span class="panel-tools"><span class="o2-panel-head__meta">共 {{ rows.length }} 条</span><label class="size-label">展示条数 <select v-model.number="size"><option :value="5">5</option><option :value="10">10</option><option :value="20">20</option></select></label></span>
      </div>
      <p v-if="messages.isLoading.value" role="status" class="mc-state">加载中…</p>
      <div v-else-if="messages.isError.value" role="alert" class="mc-state"><span>近期消息加载失败，请重试。</span><button type="button" class="o2-btn o2-btn--sm" @click="reload">重新加载</button></div>
      <p v-else-if="!rows.length" role="status" class="mc-state">暂无近期消息</p>
      <ul v-else class="o2-list message-rows">
        <li v-for="(row, i) in rows" :key="i" class="o2-list-row"><div class="o2-row-main"><span v-if="isUnread(row)" class="o2-pill o2-pill--danger">●未读</span><span class="o2-row-title">{{ noticeText(row) }}</span></div><div class="o2-row-sub"><span>{{ row.sender ?? row.from ?? '—' }}</span><span>{{ row.createTime ?? '—' }}</span></div><div class="o2-row-actions"><button type="button" class="o2-cta-link" @click="openDetail(row)">查看 <span class="o2-cta-arrow" aria-hidden="true">→</span></button></div><div v-if="expandedRowId === String(row.id ?? i)" class="mc-row-detail" role="region" aria-label="消息详情"><p class="mc-detail-content">{{ row.content ?? row.text ?? noticeText(row) }}</p><p class="mc-detail-meta">发送人 {{ row.sender ?? row.from ?? '—' }} · {{ row.createTime ?? '—' }}</p></div></li>
      </ul>
    </section>
  </div>
</template>

<script setup lang="ts">
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar } from '@oa4rust/ui'
import { workbenchService } from '../../../../packages/apis/src/domainFacades'
import { describeListError } from './listQuery'
import { describeFailure, requireSuccess } from './envelopeGuard'
const size = ref(20)
const unread = useQuery({ queryKey: ['r4', 'workbench', 'unread'], queryFn: async () => { const r: any = requireSuccess(await workbenchService.unreadCount()); return typeof r?.data?.count === 'number' ? r.data.count : null }, staleTime: 15_000 })
const unreadValue = computed<number | null>(() => unread.data.value ?? null)
const messages = useQuery({ queryKey: ['r4', 'workbench', 'messages', size], queryFn: async () => { const r: any = requireSuccess(await workbenchService.listRecentMessages(size.value)); const l = r?.data?.data ?? r?.data ?? []; return Array.isArray(l) ? l : [] } })
const rows = computed<any[]>(() => messages.data.value ?? [])
function noticeText(item: unknown): string { const row = item as Record<string, unknown>; return String(row.title ?? row.content ?? row.text ?? row.subject ?? String(row.id ?? '')) }
// 未读语义只按后端真实列 xconsumed；其它未知字段不参与，缺失时不谎报未读。
function isUnread(row: any): boolean { return row.xconsumed === false }
const noticeItems = computed(() => rows.value.slice(0, 3).map((row) => ({ content: noticeText(row), sender: row.sender ?? row.from ?? null, createTime: row.createTime ?? null })))
const loadError = computed(() => { const f = [unread, messages].find((q) => q.isError.value); return f ? describeListError('消息中心数据加载失败', f.error.value) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r4', 'workbench'] }) }
const expandedRowId = ref('')
const markReadError = ref('')
function openDetail(row: any): void { const key = String(row.id ?? expandedRowId.value); expandedRowId.value = expandedRowId.value === key ? '' : key; void markRead(row) }
async function markRead(row: any): Promise<void> {
  const id = String(row.id ?? '')
  if (!id) return
  markReadError.value = ''
  try {
    const result: any = requireSuccess(await workbenchService.markMessageRead(id))
    // 后端唯一权威字段为 xconsumed（UPDATE x_msg_message SET xconsumed=true）；markedRead 为端点回执。
    if (result?.markedRead === true || result?.data?.markedRead === true) row.xconsumed = true
    else row.xconsumed = row.xconsumed ?? true
    await qc.invalidateQueries({ queryKey: ['r4', 'workbench', 'unread'] })
    await qc.invalidateQueries({ queryKey: ['r4', 'workbench', 'messages'] })
  } catch (error) {
    markReadError.value = describeFailure('标记已读失败', error)
  }
}
</script>
<style scoped>
.message-center { max-width: 1180px; margin: 0 auto; }
.mc-error-banner { padding: var(--space-3) var(--space-4); margin-bottom: var(--space-4); border: 1px solid var(--color-error); border-radius: var(--radius-md); color: var(--color-error); background: color-mix(in srgb, var(--color-error) 8%, transparent); }
.unread-section, .list-section { margin-bottom: var(--space-4); }
.panel-tools { display: inline-flex; align-items: center; gap: var(--space-2); }
.size-label { color: var(--ink-muted); font-size: var(--font-size-xs); }
.mc-state { padding: var(--space-3); color: var(--ink-muted); }
.o2-row-title { overflow: visible; white-space: normal; text-overflow: clip; }
.mc-row-detail { margin-top: var(--space-2); padding-top: var(--space-2); border-top: 1px solid var(--hairline); }
.mc-detail-content { margin: 0 0 var(--space-2); white-space: pre-wrap; }
.mc-detail-meta { margin: 0; color: var(--ink-muted); }
button.o2-cta-link { background: transparent; border: 0; padding: 0; cursor: pointer; }
</style>
