<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="system-operations ai-page" data-testid="system-operations-view">
    <header class="soa-hero ai-panel glass-card">
      <h1>系统运行概览</h1>
      <p>只读汇总服务状态、应用部署与日志通知；数据来自领域门面，缺失以 — 占位并标注数据源。</p>
    </header>

    <section class="glass-card soa-status" role="region" aria-label="运行状态">
      <h2>运行状态</h2>
      <p v-if="appsQuery.isLoading.value" class="state">加载中...</p>
      <p v-else-if="appsLoadError" role="alert" class="state state-error">
        {{ appsLoadError }}
        <button type="button" class="btn-sm" @click="reloadApps">重试</button>
      </p>
      <p v-else-if="applications.length === 0" role="status" class="state">暂无应用数据（数据源：程序中心）——</p>
      <ul v-else class="soa-list">
        <li v-for="app in applications" :key="String(app.name ?? '—')">
          <span class="soa-name">{{ String(app.name ?? '—') }}</span>
          <span class="soa-meta">最近创建 {{ String(app.createTime ?? '—') }}</span>
        </li>
      </ul>
      <p class="soa-source">数据源：程序中心 application/list（只读）；服务健康暂无已注册端点，状态以 — 占位，不造假。</p>
    </section>

    <section class="glass-card soa-apps" role="region" aria-label="应用与部署">
      <h2>应用与部署</h2>
      <p>程序中心仅提供只读概览；完整管理请前往程序中心。</p>
      <ul class="soa-list">
        <li v-for="app in applications" :key="String(app.name ?? '—')">
          <span class="soa-name">{{ String(app.name ?? '—') }}</span>
          <span class="soa-meta">创建时间 {{ String(app.createTime ?? '—') }}</span>
        </li>
      </ul>
      <router-link to="/app/admin/program">前往程序中心 →</router-link>
    </section>

    <section class="glass-card soa-logs" role="region" aria-label="日志与通知摘要">
      <h2>日志与通知摘要</h2>
      <p v-if="logsQuery.isLoading.value" class="state">加载中...</p>
      <p v-else-if="logs.length === 0" role="status" class="state">暂无日志与通知（数据源：日志中心）——</p>
      <ul v-else class="soa-list">
        <li v-for="log in logs" :key="String(log.id ?? '—')">
          <span class="soa-name">{{ String(log.operation_type ?? '—') }}</span>
          <span class="soa-meta">{{ String(log.create_time ?? '—') }}</span>
        </li>
      </ul>
      <router-link to="/app/admin/log-viewer">查看全部日志 →</router-link>
      <p class="soa-source">数据源：日志中心 log/list（只读）；如需完整日志请使用日志查看器。</p>
    </section>
  </div>
</template>

<script setup lang="ts">
import { systemAdminService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'

/** R39 P5-01：系统运行概览 = 运行状态 + 应用与部署 + 日志通知摘要，一页只读。 */
type Row = Record<string, unknown>
function asRows(value: unknown): Row[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Row[]) : []
}

const appsQuery = useQuery({
  queryKey: ['r39', 'system-admin', 'applications'],
  queryFn: async () => asRows(await systemAdminService.listApplications()),
})
const logsQuery = useQuery({
  queryKey: ['r39', 'system-admin', 'logs'],
  queryFn: async () => asRows(await systemAdminService.listLogs()),
})
const applications = computed(() => appsQuery.data.value ?? [])
const logs = computed(() => logsQuery.data.value ?? [])
const appsLoadError = computed(() => {
  const e = appsQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reloadApps(): void {
  void appsQuery.refetch()
}
</script>

<style scoped>
.system-operations { padding: 20px; max-width: 1180px; margin: 0 auto; }
.soa-hero { padding: 20px 24px; margin-bottom: 18px; }
.soa-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.soa-hero p { margin: 0; opacity: .8; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.state { padding: 12px; opacity: .8; }
.state-error { color: #b42318; }
.soa-source { margin-top: 12px; opacity: .7; font-size: .85rem; }
.soa-list { list-style: none; padding: 0; margin: 0; }
.soa-list li { display: flex; justify-content: space-between; padding: 8px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
.soa-name { font-weight: 600; }
.soa-meta { opacity: .7; font-size: .85rem; }
</style>
