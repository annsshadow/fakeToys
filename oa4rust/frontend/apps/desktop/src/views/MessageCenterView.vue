<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="message-center page-shell" data-testid="message-center-view">
    <PageHeader title="消息中心" subtitle="未读消息与近期消息集中在这一屏。">
      <template #actions><button type="button" class="o2-btn o2-btn--sm" @click="reload">重新加载</button></template>
    </PageHeader>
    <!-- t454：页面级错误统一用共享 AsyncState（原文案；标记已读失败原本无重试按钮）。 -->
    <AsyncState v-if="loadError" :error="loadError" retry-label="重新加载" @retry="reload" />
    <AsyncState v-if="markReadError" :error="markReadError" :retryable="false" />
    <NoticeBar tone="info" text="消息内容与发送人按真实信息展示" />
    <section class="o2-card unread-section" role="region" aria-label="待阅概览">
      <div class="o2-panel-head"><h2>待阅概览</h2><span class="o2-panel-head__meta">未读 {{ unreadValue ?? '—' }} 条</span></div>
      <ul class="o2-list notice-digest" aria-label="近期消息">
        <li v-for="(item, i) in noticeItems" :key="i" class="o2-list-row"><div class="o2-row-main"><span class="o2-row-title">{{ item.content }}</span></div><div class="o2-row-sub"><span>{{ item.sender ?? '—' }}</span><span>{{ item.createTime }}</span></div></li>
      </ul>
    </section>
    <section class="o2-card notice-section" aria-label="站内通知">
      <div class="o2-panel-head">
        <h2>站内通知</h2>
        <span class="o2-panel-head__meta">未读 {{ noticeUnreadValue ?? '—' }} 条 · 共 {{ notices.length }} 条</span>
      </div>
      <ul v-if="notices.length" class="o2-list notice-rows">
          <li v-for="row in notices" :key="row.id" class="o2-list-row">
            <div class="o2-row-main">
              <span v-if="!row.isRead" class="o2-pill o2-pill--danger">●未读</span>
              <span v-else class="o2-pill">已读</span>
              <span class="o2-row-title">{{ noticeText(row) }}</span>
            </div>
            <div class="o2-row-sub"><span>站内通知</span><span>{{ timeText(row.createTime) }}</span></div>
            <div v-if="!row.isRead" class="o2-row-actions"><button type="button" class="o2-cta-link" @click="markNoticeRead(row)">标为已读</button></div>
            <div v-if="expandedNoticeId === String(row.id)" class="mc-row-detail"><p class="mc-detail-content">{{ row.body }}</p></div>
          </li>
      </ul>
      <p v-else class="o2-panel-head__meta">暂无站内通知</p>
    </section>
    <section class="o2-card list-section" role="region" aria-label="消息列表">
      <div class="o2-panel-head">
        <h2>近期消息</h2>
        <span class="panel-tools"><span class="o2-panel-head__meta">共 {{ rows.length }} 条</span><label class="size-label">展示条数 <select v-model.number="size"><option :value="5">5</option><option :value="10">10</option><option :value="20">20</option></select></label></span>
      </div>
      <AsyncState
        :loading="messages.isLoading.value"
        :error="messages.isError.value ? '近期消息加载失败，请重试。' : ''"
        retry-label="重新加载"
        @retry="reload"
      >
        <EmptyState v-if="!rows.length" title="暂无近期消息" />
        <ul v-else class="o2-list message-rows">
          <li v-for="(row, i) in rows" :key="i" class="o2-list-row"><div class="o2-row-main"><span v-if="isUnread(row)" class="o2-pill o2-pill--danger">●未读</span><span v-else class="o2-pill">已读</span><span class="o2-row-title">{{ noticeText(row) }}</span></div><div class="o2-row-sub"><span>会话 {{ conversationLabel(row) }}</span><span>{{ row.sender ?? row.from ?? '—' }}</span><span>{{ timeText(row.createTime) }}</span></div><div class="o2-row-actions"><button type="button" class="o2-cta-link" @click="openDetail(row)">查看 <span class="o2-cta-arrow" aria-hidden="true">→</span></button></div><div v-if="expandedRowId === String(row.id ?? i)" class="mc-row-detail" role="region" aria-label="消息详情"><p class="mc-detail-content">{{ row.content ?? row.text ?? noticeText(row) }}</p><p class="mc-detail-meta">发送人 {{ row.sender ?? row.from ?? '—' }} · {{ timeText(row.createTime) }}</p></div></li>
        </ul>
      </AsyncState>
    </section>
  </div>
</template>

<script setup lang="ts">
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { AsyncState, EmptyState, PageHeader, NoticeBar } from '@oa4rust/ui'
import { workbenchService } from '../../../../packages/apis/src/domainFacades'
import { formatBusinessDateTime, parseServerDate } from '../utils/date'
import { unwrapPage } from '../utils/pageEnvelope'
import { describeListError } from './listQuery'
import { describeFailure, requireSuccess } from './envelopeGuard'
const size = ref(20)
const unread = useQuery({ queryKey: ['r4', 'workbench', 'unread'], queryFn: async () => { const r: any = requireSuccess(await workbenchService.unreadCount()); return typeof r?.data?.count === 'number' ? r.data.count : null }, staleTime: 15_000 })
const unreadValue = computed<number | null>(() => unread.data.value ?? null)
const noticeUnread = useQuery({ queryKey: ['r4', 'workbench', 'noticeUnread'], queryFn: async () => { const r: any = requireSuccess(await workbenchService.noticeUnreadCount()); return typeof r?.data?.count === 'number' ? r.data.count : null }, staleTime: 15_000 })
const noticeUnreadValue = computed<number | null>(() => noticeUnread.data.value ?? null)
const noticesQuery = useQuery({
  queryKey: ['r4', 'workbench', 'notices', size],
  queryFn: async () => unwrapPage(await workbenchService.listNotice(1, size.value)).rows,
})
const notices = computed<any[]>(() => noticesQuery.data.value ?? [])
const expandedNoticeId = ref('')
const messages = useQuery({ queryKey: ['r4', 'workbench', 'messages', size], queryFn: async () => { const r: any = requireSuccess(await workbenchService.listRecentMessages(size.value)); const l = r?.data?.data ?? r?.data ?? []; return Array.isArray(l) ? l : [] } })
const rows = computed<any[]>(() => messages.data.value ?? [])
function noticeText(item: unknown): string { const row = item as Record<string, unknown>; return String(row.title ?? row.content ?? row.text ?? row.subject ?? String(row.id ?? '')) }
// t124：已读状态来自后端 per-person 水位的 isRead 字段；缺失时不谎报未读。
function isUnread(row: any): boolean { return row.isRead === false }
function conversationLabel(row: any): string { const id = String(row.conversationId ?? ''); return id ? id.slice(0, 8) : '—' }
// 时间展示统一为 YYYY-MM-DD HH:mm：先判可解析，再交给既有 formatBusinessDateTime。
// 该函数解析失败时回落原始值，而本页要求空值/脏值显示「—」，故这里先判一次（不新建格式化逻辑）。
function timeText(value: unknown): string { return parseServerDate(value) ? formatBusinessDateTime(value) : '—' }
const noticeItems = computed(() => {
  const digest = notices.value.slice(0, 3).map((row) => ({
    content: noticeText(row),
    sender: '站内通知',
    createTime: timeText(row.createTime),
  }))
  return digest.length ? digest : rows.value.slice(0, 3).map((row) => ({ content: noticeText(row), sender: row.sender ?? row.from ?? null, createTime: timeText(row.createTime) }))
})
const loadError = computed(() => { const f = [unread, messages].find((q) => q.isError.value); return f ? describeListError('消息中心数据加载失败', f.error.value) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r4', 'workbench'] }) }
const expandedRowId = ref('')
const markReadError = ref('')
// 在途去重：同一会话的 markRead 还没回来时，重复点击「查看」不再发第二个请求。
const markingRead = new Set<string>()
function openDetail(row: any): void {
  const key = String(row.id ?? expandedRowId.value)
  const opening = expandedRowId.value !== key
  expandedRowId.value = opening ? key : ''
  // 只在「展开 + 仍未读」时标记已读：折叠、已读行、在途请求都不再触发。
  if (opening && isUnread(row)) void markRead(row)
}
async function markRead(row: any): Promise<void> {
  const conversationId = String(row.conversationId ?? '')
  if (!conversationId) { markReadError.value = '该消息缺少会话标识，无法标记已读'; return }
  if (markingRead.has(conversationId)) return
  markingRead.add(conversationId)
  markReadError.value = ''
  try {
    const result: any = requireSuccess(await workbenchService.markMessageRead(conversationId))
    // t124：inbox/read 回 { updated, person }，updated > 0 才表示会话水位真的前移。
    const updated = Number(result?.updated ?? result?.data?.updated ?? 0)
    if (updated > 0) row.isRead = true
    await qc.invalidateQueries({ queryKey: ['r4', 'workbench', 'unread'] })
    await qc.invalidateQueries({ queryKey: ['r4', 'workbench', 'messages'] })
  } catch (error) {
    markReadError.value = describeFailure('标记已读失败', error)
  } finally {
    markingRead.delete(conversationId)
  }
}
async function markNoticeRead(row: any): Promise<void> {
  markReadError.value = ''
  try {
    requireSuccess(await workbenchService.readNotice(String(row.id)))
    await qc.invalidateQueries({ queryKey: ['r4', 'workbench', 'notices'] })
    await qc.invalidateQueries({ queryKey: ['r4', 'workbench', 'noticeUnread'] })
  } catch (error) {
    markReadError.value = describeFailure('标记已读失败', error)
  }
}
</script>
<style scoped>
.message-center { max-width: 1180px; margin: 0 auto; }
.unread-section, .list-section { margin-bottom: var(--space-4); }
.panel-tools { display: inline-flex; align-items: center; gap: var(--space-2); }
.size-label { color: var(--ink-muted); font-size: var(--font-size-xs); }
.o2-row-title { overflow: visible; white-space: normal; text-overflow: clip; }
.mc-row-detail { margin-top: var(--space-2); padding-top: var(--space-2); border-top: 1px solid var(--hairline); }
.mc-detail-content { margin: 0 0 var(--space-2); white-space: pre-wrap; }
.mc-detail-meta { margin: 0; color: var(--ink-muted); }
button.o2-cta-link { background: transparent; border: 0; padding: 0; cursor: pointer; }
</style>
