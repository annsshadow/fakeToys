<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="admin-programs ai-page" data-testid="admin-programs-view">
    <header class="apm-hero ai-panel glass-card">
      <h1>程序与部署</h1>
      <p>程序列表、部署状态与受控操作区一页呈现；数据来自领域门面，缺失以 — 占位并标注数据源。</p>
    </header>

    <section class="glass-card apm-overview" role="region" aria-label="程序概览">
      <h2>程序概览</h2>
      <p>数据源：程序中心 application/list（GET，只读）；当前载入 {{ applications.length }} 个程序，创建时间按列名 createTime 取值。</p>
      <p class="apm-source">受限操作须前往程序中心执行；本页仅汇总只读视图，不伪造写按钮。</p>
    </section>

    <section class="glass-card apm-list" role="region" aria-label="程序列表">
      <h2>程序列表</h2>
      <p v-if="appsQuery.isLoading.value" class="state">加载中...</p>
      <p v-else-if="appsLoadError" role="alert" class="state state-error">
        {{ appsLoadError }}
        <button type="button" class="btn-sm" @click="reloadApplications">重试</button>
      </p>
      <p v-else-if="applications.length === 0" role="status" class="state">暂无程序数据（数据源：application/list）——</p>
      <ul v-else class="apm-list-ul">
        <li v-for="app in applications" :key="applicationKey(app)">
          <span class="apm-name">{{ String(app.name ?? '—') }}</span>
          <span class="apm-meta">创建时间 {{ String(app.createTime ?? '—') }}</span>
        </li>
      </ul>
    </section>

    <section class="glass-card apm-actions" role="region" aria-label="受控操作区">
      <h2>受控操作区</h2>
      <p role="status" class="state">程序启停、部署与配置写入属于受控操作，本页只读：按钮 disabled，前往程序中心执行。</p>
      <button type="button" disabled>部署（只读，disabled）</button>
      <router-link to="/app/admin/program">前往程序中心 →</router-link>
      <router-link to="/app/admin/log-viewer">查看日志 →</router-link>
      <p class="apm-source">数据源：程序中心 application/list（只读）；日志中心 log/list 另见 R39 概览页。</p>
    </section>
  </div>
</template>

<script setup lang="ts">
import { systemAdminService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'

/** R43 P5-05：程序与部署 = 程序概览 + 程序列表 + 受控操作区，复用 systemAdminService 只读门面。 */
type Row = Record<string, unknown>
function asRows(value: unknown): Row[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Row[]) : []
}
function applicationKey(row: Row): string {
  return String(row.id ?? row.name ?? row.appName ?? '—')
}

const appsQuery = useQuery({
  queryKey: ['r43', 'admin', 'programs'],
  queryFn: async () => asRows(await systemAdminService.listApplications()),
})
const applications = computed(() => appsQuery.data.value ?? [])
const appsLoadError = computed(() => {
  const e = appsQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reloadApplications(): void {
  void appsQuery.refetch()
}
</script>

<style scoped>
.admin-programs { padding: 20px; max-width: 1180px; margin: 0 auto; }
.apm-hero { padding: 20px 24px; margin-bottom: 18px; }
.apm-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.apm-hero p { margin: 0; opacity: .8; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.state { padding: 12px; opacity: .8; }
.state-error { color: #b42318; }
.apm-source { margin-top: 12px; opacity: .7; font-size: .85rem; }
.apm-list-ul { list-style: none; padding: 0; margin: 0; }
.apm-list-ul li { display: flex; justify-content: space-between; padding: 8px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
.apm-name { font-weight: 600; }
.apm-meta { opacity: .7; font-size: .85rem; }
</style>
