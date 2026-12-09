<template>
  <div class="page-shell account-management" data-testid="account-management-view">
    <PageHeader title="账号管理" subtitle="账号概览 → 账号列表 → 返回通讯录。只读汇总组织人员账号，数据来自领域门面已注册端点，缺失以 — 占位。" />
    <NoticeBar tone="info" text="本页为组织通讯录账号视角的只读聚合；无专用账号写端点，不提供增删改。" />

    <section class="o2-card am-overview" role="region" aria-label="账号概览">
      <div class="o2-panel-head">
        <h2>账号概览</h2>
        <span class="o2-panel-head__meta">只读聚合 · 组织人员名册</span>
      </div>
      <p class="am-source" role="alert">数据源：组织人员名册只读端点 GET /users/list；字段按 id/name/mobile/email/unitId 列名取值，无专用账号写端点，故本页不提供增删改，相关字段以 — 占位，不造假。</p>
      <form class="o2-searchbar" role="search" @submit.prevent="onSearch">
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="am-q">搜索账号</label>
          <input id="am-q" v-model="keyword" placeholder="搜索姓名 / 手机 / 邮箱" aria-label="搜索账号" />
        </span>
        <span class="o2-searchbar__actions">
          <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
          <button v-if="appliedKeyword" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearKeyword">清除筛选</button>
        </span>
      </form>
    </section>

    <section class="o2-card am-accounts" role="region" aria-label="账号列表">
      <div class="o2-panel-head">
        <h2>账号列表</h2>
        <span class="o2-panel-head__meta">共 {{ filteredAccounts.length }} 个账号</span>
        <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm am-retry" @click="reloadAccounts">重新加载</button>
      </div>
      <div v-if="accounts.length > 0 && !accountsQuery.isLoading.value" class="o2-table-head am-table-head" aria-hidden="true">
        <span>姓名</span><span>手机</span><span>邮箱</span><span>部门</span>
      </div>
      <AsyncState :loading="accountsQuery.isLoading.value" :error="accountsLoadError" @retry="reloadAccounts">
        <EmptyState v-if="accounts.length === 0" title="暂无账号数据" description="数据源：组织人员名册只读端点" />
        <ul v-else class="am-list o2-table-wrap" data-testid="am-list">
          <li v-for="row in pagedAccounts" :key="accountKey(row)" class="o2-table-row">
            <div class="o2-row-lead">
              <span class="o2-avatar" aria-hidden="true">{{ initials(row) }}</span>
              <span class="o2-cell-strong">{{ String(row.name ?? '—') }}</span>
            </div>
            <span class="o2-cell"><span class="o2-cell-key">手机</span>{{ String(row.mobile ?? '—') }}</span>
            <span class="o2-cell"><span class="o2-cell-key">邮箱</span>{{ String(row.email ?? '—') }}</span>
            <span class="o2-cell"><span class="o2-cell-key">部门</span>{{ String(row.unitId ?? '—') }}</span>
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
// 头像首字：取姓名前两字，无姓名时退回账号键首字；只做展示，不参与业务判断。
function initials(row: Row): string { const name = String(row.name ?? row.unique ?? '?').trim(); return name ? name.slice(0, 2) : '?' }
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
function clearKeyword(): void { keyword.value = ''; appliedKeyword.value = ''; page.value = 1 }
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
/* 只保留本页布局胶水；表格行/单元格/检索条/头像一律消费 o2-design.css 的共享原语。 */
.account-management { max-width: 1180px; margin: 0 auto; }
.am-overview, .am-accounts, .am-back { margin-bottom: var(--space-3); }
.am-source { margin: 0 0 var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.am-list { list-style: none; padding: 0; margin: 0; border-top: 0; border-radius: 0 0 var(--radius-md) var(--radius-md); }
.am-table-head { margin-top: var(--space-2); }
</style>
