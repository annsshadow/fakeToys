<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="approval-cc ai-page" data-testid="approval-cc-view">
    <header class="cc-hero ai-panel glass-card">
      <h1>抄送我的</h1>
      <p>这里只列出抄送给我的待阅记录，审批办理请到待我审批。</p>
    </header>

    <section class="glass-card overview-section" role="region" aria-label="待阅概览">
      <h2>待阅概览</h2>
      <p class="cc-count">{{ rows.length }}</p>
      <p class="cc-limit">标题、应用与流程按记录真字段显示；缺失时以破折号占位；仅列出抄送给我的待阅记录。</p>
    </section>

    <section class="glass-card list-section" role="region" aria-label="待阅列表">
      <h2>待阅列表</h2>
      <p v-if="query.isLoading.value" role="status" class="cc-state">加载中...</p>
      <div v-else-if="loadError" role="alert" class="cc-state cc-error"><span>{{ loadError }}</span><button type="button" class="btn-sm" @click="reload">重试</button></div>
      <p v-else-if="!rows.length" role="status" class="cc-state">暂无待阅记录</p>
      <ul v-else class="cc-rows">
        <li v-for="row in rows" :key="row.id" class="cc-row" data-testid="approval-cc-row">
          <span class="cc-title">标题：{{ row.title ?? '—' }}</span>
          <span class="cc-app">应用：{{ row.applicationName ?? '—' }}</span>
          <span class="cc-process">流程：{{ row.processName ?? '—' }}</span>
          <span class="cc-id">记录号：{{ row.id }}</span>
          <span class="cc-time">记录时间：{{ row.createTime ?? row.updateTime }}</span>
        </li>
      </ul>
    </section>

    <section class="glass-card back-section" role="region" aria-label="返回审批">
      <h2>返回审批</h2>
      <p>需要处理审批任务时，前往待我审批。</p>
      <router-link to="/app/approval/todo">前往待我审批 →</router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'
import { describeListError } from './listQuery'

interface CcRow {
  id?: string
  title?: string
  applicationName?: string
  processName?: string
  createTime?: string
  updateTime?: string
}

const query = useQuery({
  queryKey: ['r29', 'approval', 'cc'],
  queryFn: async () => {
    const response: any = await approvalTaskService.listMyReads(1, 20)
    const list = response?.data?.data ?? response?.data ?? []
    return (Array.isArray(list) ? list : []) as CcRow[]
  },
  staleTime: 30_000,
})
const rows = computed<CcRow[]>(() => query.data.value ?? [])
const loadError = computed(() => {
  const e = query.error.value
  return e ? describeListError('待阅记录加载失败', e) : ''
})
const qc = useQueryClient()
function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc'] })
}
</script>

<style scoped>
.approval-cc { padding: 20px; max-width: 1180px; margin: 0 auto; }
.cc-hero { padding: 20px 24px; margin-bottom: 18px; }
.cc-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.cc-hero p { margin: 0; opacity: .8; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.cc-count { font-size: 2rem; font-weight: 700; margin: 0; }
.cc-limit { opacity: .75; font-size: .9rem; }
.cc-state { padding: 12px; opacity: .8; }
.cc-error { display: flex; gap: 12px; align-items: center; }
.cc-row { display: flex; flex-wrap: wrap; gap: 14px; padding: 8px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
</style>
