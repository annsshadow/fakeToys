<template>
  <div class="page-shell account-management" data-testid="account-management-view">
    <PageHeader title="账号管理" subtitle="账号概览 → 账号列表 → 返回通讯录。只读汇总组织人员账号，数据来自领域门面已注册端点，缺失以 — 占位。" />
    <NoticeBar tone="info" text="本页为组织通讯录账号视角的只读聚合；无专用账号写端点，不提供增删改。" />

    <section class="o2-card am-overview" role="region" aria-label="账号概览">
      <h2>账号概览</h2>
      <p class="am-source" role="alert">数据源：组织人员名册只读端点 GET /users/list；字段按 id/name/mobile/email/unitId 列名取值，无专用账号写端点，故本页不提供增删改，相关字段以 — 占位，不造假。</p>
      <form class="am-search" role="search" @submit.prevent="onSearch">
        <label class="sr-only" for="am-q">搜索账号</label>
        <input id="am-q" v-model="keyword" placeholder="搜索姓名 / 手机 / 邮箱" aria-label="搜索账号" />
        <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
      </form>
    </section>

    <section class="o2-card am-accounts" role="region" aria-label="账号列表">
      <h2>账号列表</h2>
      <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm am-retry" @click="reloadAccounts">重新加载</button>
      <AsyncState :loading="accountsQuery.isLoading.value" :error="accountsLoadError" @retry="reloadAccounts">
        <EmptyState v-if="accounts.length === 0" title="暂无账号数据" description="数据源：组织人员名册只读端点" />
        <ul v-else class="am-list o2-table-wrap" data-testid="am-list">
          <li v-for="row in pagedAccounts" :key="accountKey(row)" class="o2-table-row">
            <span class="o2-cell-strong">{{ String(row.name ?? '—') }}</span>
            <span class="o2-cell">手机 {{ String(row.mobile ?? '—') }}</span>
            <span class="o2-cell">邮箱 {{ String(row.email ?? '—') }}</span>
            <span class="o2-cell">部门 {{ String(row.unitId ?? '—') }}</span>
          </li>
        </ul>
        <Pagination :page="page" :page-size="pageSize" :total="filteredAccounts.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </AsyncState>
    </section>

    <section class="o2-card am-back" role="region" aria-label="返回通讯录">
      <h2>返回通讯录</h2>
      <p>完整组织与人员信息请在通讯录查看。</p>
      <router-link class="o2-cta-link" to="/org/directory">返回通讯录 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination } from '@oa4rust/ui'
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
type Row = Record<string, unknown>
function asRows(value: unknown): Row[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Row[]) : []
}
function accountKey(row: Row): string { return String(row.id ?? row.unique ?? row.name ?? '—') }
const accountsQuery = useQuery({ queryKey: ['r41', 'org', 'accounts'], queryFn: async () => asRows(await orgPersonService.listUsers()) })
const accounts = computed(() => accountsQuery.data.value ?? [])
const accountsLoadError = computed(() => { const e = accountsQuery.error.value; return e instanceof Error ? e.message : '' })
function reloadAccounts(): void { void accountsQuery.refetch() }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
const keyword = ref('')
const appliedKeyword = ref('')
const page = ref(1)
const pageSize = ref(20)
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
const filteredAccounts = computed(() => {
  const q = appliedKeyword.value.toLowerCase()
  if (!q) return accounts.value
  return accounts.value.filter((row) => [row.name, row.mobile, row.email].some((v) => String(v ?? '').toLowerCase().includes(q)))
})
const pagedAccounts = computed(() => filteredAccounts.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
const totalPages = computed(() => Math.max(1, Math.ceil(filteredAccounts.value.length / pageSize.value)))
watch(totalPages, (n) => { if (page.value > n) page.value = n })
</script>

<style scoped>
.account-management { max-width: 1180px; margin: 0 auto; }
.o2-card { padding: var(--space-4); margin-bottom: var(--space-3); }
.o2-card h2 { font-size: 1.05rem; margin: 0 0 var(--space-3); }
.am-source { margin-top: var(--space-3); color: var(--ink-muted); font-size: .85rem; }
.am-search { display: flex; gap: var(--space-2); margin-top: var(--space-3); flex-wrap: wrap; }
.am-search input { flex: 1 1 220px; }
.am-list { list-style: none; padding: 0; margin: 0; }
</style>
