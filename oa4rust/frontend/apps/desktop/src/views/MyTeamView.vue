<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="my-team ai-page" data-testid="my-team-view">
    <section class="glass-card mt-overview" role="region" aria-label="团队概览">
      <h1>组织人员名册</h1>
      <h2>名册概览</h2>
      <p>本页当前仅能读取全量组织人员名册（只读端点 GET /api/users/list），尚无可用的“我的团队”归属数据源；因此以下为全量名册视图，而非按主管归属过滤的团队列表。待后端提供团队/归属关系端点后，将按团队维度收敛展示，绝不将全量名册冒充为“我的团队”。</p>
      <p class="mt-source">数据源：组织人员名册只读端点 GET /api/users/list；成员字段按 id/name/mobile/email/unitId 列名取值，缺失以 — 占位，不造假。</p>
    </section>

    <section class="glass-card mt-members" role="region" aria-label="成员列表">
      <h2>名册列表</h2>
      <form class="mt-search" role="search" @submit.prevent="onSearch">
        <label class="sr-only" for="mt-q">搜索姓名 / 手机 / 邮箱</label>
        <input id="mt-q" v-model="searchInput" placeholder="搜索姓名 / 手机 / 邮箱" aria-label="搜索名册成员" />
        <button type="submit" class="btn-sm">搜索</button>
        <button v-if="appliedSearch" type="button" class="btn-sm" @click="clearSearch">清除</button>
      </form>
      <p v-if="membersQuery.isLoading.value" class="state">加载中...</p>
      <p v-else-if="membersLoadError" role="alert" class="state state-error">
        {{ membersLoadError }}
        <button type="button" class="btn-sm" @click="reloadMembers">重试</button>
      </p>
      <p v-else-if="members.length === 0" role="status" class="state">暂无团队成员（数据源：组织人员名册只读端点）——</p>
      <ul v-else-if="filtered.length > 0" class="mt-list">
        <li v-for="row in paged" :key="memberKey(row)">
          <router-link :to="'/app/org/person/' + String(row.id ?? '')">
            <span class="mt-name">{{ String(row.name ?? '—') }}</span>
            <span class="mt-meta">手机 {{ String(row.mobile ?? '—') }}</span>
            <span class="mt-meta">邮箱 {{ String(row.email ?? '—') }}</span>
            <span class="mt-meta" :data-unit="String(row.unitId ?? '')">部门 {{ unitLabel(row) }}</span>
          </router-link>
        </li>
      </ul>
      <p v-else role="status" class="state">没有匹配的名册成员</p>
      <nav v-if="filtered.length > pageSize" class="mt-pager" aria-label="名册分页">
        <button type="button" class="btn-sm" :disabled="page === 1" @click="page = page - 1">上一页</button>
        <span class="mt-page-info">第 {{ page }} / {{ totalPages }} 页 · 共 {{ filtered.length }} 人</span>
        <button type="button" class="btn-sm" :disabled="page >= totalPages" @click="page = page + 1">下一页</button>
      </nav>
    </section>

    <section class="glass-card mt-attendance" role="region" aria-label="出勤异常摘要">
      <h2>出勤异常摘要</h2>
      <p role="status" class="state">出勤异常摘要数据源暂不可用，暂无可展示的异常记录；人员详情可经成员列表进入查看。</p>
    </section>
  </div>
</template>

<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'

/** R45 我的团队：成员走真实人员名册只读端点；出勤异常无专门数据源，按 R16c 诚实降级。
 *  R2-B：当前后端无“我的团队”归属端点，故显式标注为全量名册；department 名映射取自部门树只读端点。
 */
type Row = Record<string, unknown>
function asRows(value: unknown): Row[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Row[]) : []
}
function memberKey(row: Row): string {
  return String(row.id ?? row.unique ?? row.name ?? '—')
}

const membersQuery = useQuery({
  queryKey: ['r45', 'org', 'my-team'],
  queryFn: async () => asRows(await orgPersonService.listUsers()),
})
const members = computed(() => membersQuery.data.value ?? [])

// 部门 unitId → 可读名称映射（来自部门树只读端点，退化时按 id 原样显示）。
const deptQuery = useQuery({
  queryKey: ['r45', 'org', 'department-tree'],
  queryFn: async () => asRows(await orgPersonService.getDepartmentTree()),
})
const unitNames = computed<Map<string, string>>(() => {
  const map = new Map<string, string>()
  function walk(rows: Row[]): void {
    for (const row of rows) {
      const id = String(row.id ?? row.unitId ?? '')
      const name = String(row.name ?? row.unitName ?? '')
      if (id && name) map.set(id, name)
      const children = (row as any)?.children
      if (Array.isArray(children)) walk(children as Row[])
    }
  }
  walk(deptQuery.data.value ?? [])
  return map
})
function unitLabel(row: Row): string {
  const id = String(row.unitId ?? '')
  if (!id) return '—'
  return unitNames.value.get(id) ?? id
}

// 搜索与分页：均在本地对已取数名册过滤，不重复请求、不放大后端。
const searchInput = ref('')
const appliedSearch = ref('')
const page = ref(1)
const pageSize = 20
function onSearch(): void {
  appliedSearch.value = searchInput.value.trim()
  page.value = 1
}
function clearSearch(): void {
  searchInput.value = ''
  appliedSearch.value = ''
  page.value = 1
}
const filtered = computed(() => {
  const q = appliedSearch.value.toLowerCase()
  if (!q) return members.value
  return members.value.filter((row) =>
    [row.name, row.mobile, row.email].some((v) => String(v ?? '').toLowerCase().includes(q)))
})
const totalPages = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize)))
const paged = computed(() => filtered.value.slice((page.value - 1) * pageSize, page.value * pageSize))
watch(totalPages, (n) => { if (page.value > n) page.value = n })

const membersLoadError = computed(() => {
  const e = membersQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reloadMembers(): void {
  void membersQuery.refetch()
  void deptQuery.refetch()
}
</script>

<style scoped>
.my-team { padding: var(--space-5); max-width: 1180px; margin: 0 auto; }
.glass-card { padding: var(--space-4); margin-bottom: var(--space-5); border-radius: var(--radius-lg); background: var(--surface); border: 1px solid var(--border-subtle); box-shadow: var(--shadow-elev-1); }
.glass-card h1 { font-size: 1.6rem; margin: 0 0 var(--space-2); color: var(--text-primary); }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 var(--space-3); color: var(--text-primary); }
.state { padding: var(--space-3); color: var(--text-muted); }
.state-error { color: var(--danger); }
.mt-source { margin-top: var(--space-3); color: var(--text-muted); font-size: .85rem; }
.mt-search { display: flex; gap: var(--space-2); flex-wrap: wrap; margin-bottom: var(--space-3); }
.mt-search input { flex: 1 1 220px; min-width: 0; padding: var(--space-2) var(--space-3); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-elevated); color: var(--text-primary); }
.btn-sm { padding: var(--space-2) var(--space-3); border: 1px solid var(--border-subtle); border-radius: var(--radius-md); background: var(--bg-elevated); color: var(--text-primary); cursor: pointer; }
.btn-sm:disabled { opacity: .5; cursor: not-allowed; }
.mt-list { list-style: none; padding: 0; margin: 0; }
.mt-list li { padding: var(--space-2) 0; border-bottom: 1px solid var(--border-subtle); }
.mt-list a { display: flex; gap: var(--space-4); flex-wrap: wrap; text-decoration: none; color: inherit; }
.mt-name { font-weight: 600; color: var(--color-primary, var(--brand)); }
.mt-meta { color: var(--text-muted); font-size: .85rem; }
.mt-pager { display: flex; align-items: center; gap: var(--space-3); margin-top: var(--space-4); flex-wrap: wrap; }
.mt-page-info { color: var(--text-muted); font-size: .85rem; }
@media (max-width: 720px) {
  .my-team { padding: var(--space-3); }
  .mt-list a { flex-direction: column; gap: var(--space-1); }
  .mt-search input { flex-basis: 100%; }
}
</style>
