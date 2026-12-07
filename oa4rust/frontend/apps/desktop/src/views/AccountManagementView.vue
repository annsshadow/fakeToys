<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="account-management ai-page" data-testid="account-management-view">
    <header class="am-hero ai-panel glass-card">
      <h1>账号管理</h1>
      <p>账号概览 → 账号列表 → 返回通讯录。只读汇总组织人员账号，数据来自领域门面已注册端点，缺失以 — 占位。</p>
    </header>

    <section class="glass-card am-overview" role="region" aria-label="账号概览">
      <h2>账号概览</h2>
      <p>本页为组织通讯录账号视角的只读聚合：账号条目来自人员名册端点，字段按名显式取值。</p>
      <p class="am-source">数据源：组织人员名册只读端点 GET /api/users/list；字段按 id/name/mobile/email/unitId 列名取值，无专用账号写端点，故本页不提供增删改，相关字段以 — 占位，不造假。</p>
    </section>

    <section class="glass-card am-accounts" role="region" aria-label="账号列表">
      <h2>账号列表</h2>
      <p v-if="accountsQuery.isLoading.value" class="state">加载中...</p>
      <p v-else-if="accountsLoadError" role="alert" class="state state-error">
        {{ accountsLoadError }}
        <button type="button" class="btn-sm" @click="reloadAccounts">重试</button>
      </p>
      <p v-else-if="accounts.length === 0" role="status" class="state">暂无账号数据（数据源：组织人员名册只读端点）——</p>
      <ul v-else class="am-list">
        <li v-for="row in accounts" :key="accountKey(row)">
          <span class="am-name">{{ String(row.name ?? '—') }}</span>
          <span class="am-meta">手机 {{ String(row.mobile ?? '—') }}</span>
          <span class="am-meta">邮箱 {{ String(row.email ?? '—') }}</span>
          <span class="am-meta">部门 {{ String(row.unitId ?? '—') }}</span>
        </li>
      </ul>
    </section>

    <section class="glass-card am-back" role="region" aria-label="返回通讯录">
      <h2>返回通讯录</h2>
      <p>完整组织与人员信息请在通讯录查看。</p>
      <router-link to="/app/org/directory">返回通讯录 →</router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'

/** R41：账号管理 = 账号概览 + 账号列表 + 返回通讯录，数据与通讯录同源只读。 */
type Row = Record<string, unknown>
function asRows(value: unknown): Row[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Row[]) : []
}
function accountKey(row: Row): string {
  return String(row.id ?? row.unique ?? row.name ?? '—')
}

const accountsQuery = useQuery({
  queryKey: ['r41', 'org', 'accounts'],
  queryFn: async () => asRows(await orgPersonService.listUsers()),
})
const accounts = computed(() => accountsQuery.data.value ?? [])
const accountsLoadError = computed(() => {
  const e = accountsQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reloadAccounts(): void {
  void accountsQuery.refetch()
}
</script>

<style scoped>
.account-management { padding: 20px; max-width: 1180px; margin: 0 auto; }
.am-hero { padding: 20px 24px; margin-bottom: 18px; }
.am-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.am-hero p { margin: 0; opacity: .8; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.state { padding: 12px; opacity: .8; }
.state-error { color: #b42318; }
.am-source { margin-top: 12px; opacity: .7; font-size: .85rem; }
.am-list { list-style: none; padding: 0; margin: 0; }
.am-list li { display: flex; gap: 16px; padding: 8px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
.am-name { font-weight: 600; }
.am-meta { opacity: .7; font-size: .85rem; }
</style>
