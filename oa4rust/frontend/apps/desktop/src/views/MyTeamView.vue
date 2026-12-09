<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="page-shell my-team" data-testid="my-team-view">
    <PageHeader title="我的团队" subtitle="当前登录人真实归属的成员视图" />
    <NoticeBar tone="info" text="成员来自团队归属权威端点 GET /org/team/members（按当前登录人的 leader_id / team_name 过滤）；无归属显示空态，绝不回退全量名册，字段缺失以 — 占位。" />
    <section class="o2-card mt-overview" role="region" aria-label="名册概览">
      <h2>名册概览</h2>
      <p>数据源：团队归属权威端点 GET /org/team/members；字段按 id/name/mobile/email/unitId 列名取值，缺失以 — 占位。</p>
    </section>
    <section class="o2-card mt-members" role="region" aria-label="团队成员">
      <div class="o2-panel-head">
        <h2>团队成员</h2>
        <span class="o2-panel-head__meta">共 {{ filtered.length }} 人</span>
      </div>
      <form class="o2-searchbar" role="search" @submit.prevent="onSearch">
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="mt-q">搜索姓名 / 手机 / 邮箱</label>
          <input id="mt-q" v-model="searchInput" placeholder="输入关键字后回车或点搜索" aria-label="搜索团队成员" />
        </span>
        <span class="o2-searchbar__actions">
          <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
          <button v-if="appliedSearch" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearSearch">清除</button>
        </span>
      </form>
      <AsyncState :loading="membersQuery.isLoading.value" :error="membersLoadError" @retry="reloadMembers">
        <EmptyState v-if="members.length === 0" title="暂无团队成员" description="当前登录人未关联团队归属；数据源：GET /org/team/members" />
        <div v-else-if="filtered.length > 0" class="o2-table-wrap">
          <table class="o2-table mt-table">
            <thead><tr><th>姓名</th><th>手机</th><th>邮箱</th><th>部门</th><th>操作</th></tr></thead>
            <tbody>
              <tr v-for="row in paged" :key="memberKey(row)">
                <td class="o2-cell-strong">{{ String(row.name ?? '—') }}</td>
                <td>{{ String(row.mobile ?? '—') }}</td>
                <td>{{ String(row.email ?? '—') }}</td>
                <td :data-unit="String(row.unitId ?? '')">{{ unitLabel(row) }}</td>
                <td class="o2-cell-actions"><router-link class="o2-btn o2-btn--ghost o2-btn--sm" :to="'/org/person/' + String(row.id ?? '')">查看 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link></td>
              </tr>
            </tbody>
          </table>
        </div>
        <EmptyState v-else title="没有匹配的团队成员" />
        <Pagination :page="page" :page-size="pageSize" :total="filtered.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </AsyncState>
      <div class="mt-maintenance" data-testid="mt-member-maintenance">
        <div class="o2-panel-head">
          <h3>成员维护</h3>
          <span class="o2-panel-head__meta">后端仅 GET /org/team/members</span>
        </div>
        <p class="mt-gap" role="note">团队成员归属由 leader_id / team_name 决定，后端未注册任何团队写路由（新增、移除、调整角色均无端点），因此本页不提供写操作，也不伪造成功。人员资料（姓名 / 手机 / 邮箱 / 锁定 / 重置密码）可从成员行「查看」进入人员详情，或前往通讯录与账号管理维护。</p>
        <div class="mt-maintenance-actions">
          <router-link class="o2-btn o2-btn--ghost o2-btn--sm" to="/org/directory">前往通讯录维护人员</router-link>
          <router-link class="o2-btn o2-btn--ghost o2-btn--sm" to="/org/accounts">前往账号管理</router-link>
        </div>
      </div>
    </section>
    <section class="o2-card mt-attendance" role="region" aria-label="出勤异常摘要">
      <h2>出勤异常摘要</h2>
      <EmptyState title="出勤异常摘要数据源暂不可用" description="暂无可展示的异常记录；人员详情可经成员列表进入查看" tone="unavailable" />
    </section>
  </div>
</template>
<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination } from '@oa4rust/ui'
type Row = Record<string, unknown>
function asRows(value: unknown): Row[] { const list = (value as any)?.data?.data ?? (value as any)?.data ?? value; return Array.isArray(list) ? (list as Row[]) : [] }
function memberKey(row: Row): string { return String(row.id ?? row.unique ?? row.name ?? '—') }
const membersQuery = useQuery({ queryKey: ['r45', 'org', 'my-team'], queryFn: async () => asRows(await orgPersonService.teamMembers()) })
const members = computed(() => membersQuery.data.value ?? [])
const deptQuery = useQuery({ queryKey: ['r45', 'org', 'department-tree'], queryFn: async () => asRows(await orgPersonService.getDepartmentTree()) })
const unitNames = computed<Map<string, string>>(() => {
  const map = new Map<string, string>()
  function walk(rows: Row[]): void {
    for (const row of rows) {
      const id = String(row.id ?? row.unitId ?? ''); const name = String(row.name ?? row.unitName ?? '')
      if (id && name) map.set(id, name)
      const children = (row as any)?.children
      if (Array.isArray(children)) walk(children as Row[])
    }
  }
  walk(deptQuery.data.value ?? [])
  return map
})
function unitLabel(row: Row): string { const id = String(row.unitId ?? ''); return id ? unitNames.value.get(id) ?? id : '—' }
const searchInput = ref(''); const appliedSearch = ref(''); const page = ref(1); const pageSize = ref(20)
function onSearch(): void { appliedSearch.value = searchInput.value.trim(); page.value = 1 }
function clearSearch(): void { searchInput.value = ''; appliedSearch.value = ''; page.value = 1 }
const filtered = computed(() => { const q = appliedSearch.value.toLowerCase(); return q ? members.value.filter((row) => [row.name, row.mobile, row.email].some((v) => String(v ?? '').toLowerCase().includes(q))) : members.value })
const totalPages = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize.value)))
const paged = computed(() => filtered.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
watch(totalPages, (n) => { if (page.value > n) page.value = n })
const membersLoadError = computed(() => { const e = membersQuery.error.value; return e instanceof Error ? e.message : '' })
function reloadMembers(): void { void membersQuery.refetch(); void deptQuery.refetch() }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
</script>
<style scoped>
.my-team { max-width: 1180px; margin: 0 auto; }
.mt-overview, .mt-members, .mt-attendance { margin-bottom: var(--space-3); }
.mt-maintenance { margin-top: var(--space-4); padding-top: var(--space-3); border-top: 1px solid var(--hairline); }
.mt-maintenance h3 { margin: 0; font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); }
.mt-gap { margin: 0 0 var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.mt-maintenance-actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
</style>
