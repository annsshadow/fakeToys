<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="my-team ai-page" data-testid="my-team-view">
    <section class="glass-card mt-overview" role="region" aria-label="团队概览">
      <h1>我的团队</h1>
      <h2>团队概览</h2>
      <p>主管团队视角：团队成员列表来自组织人员名册只读端点，字段按名显式取值；出勤异常摘要依赖专门数据源，当前不可用。</p>
      <p class="mt-source">数据源：组织人员名册只读端点 GET /api/users/list；成员字段按 id/name/mobile/email/unitId 列名取值，缺失以 — 占位，不造假。</p>
    </section>

    <section class="glass-card mt-members" role="region" aria-label="成员列表">
      <h2>成员列表</h2>
      <p v-if="membersQuery.isLoading.value" class="state">加载中...</p>
      <p v-else-if="membersLoadError" role="alert" class="state state-error">
        {{ membersLoadError }}
        <button type="button" class="btn-sm" @click="reloadMembers">重试</button>
      </p>
      <p v-else-if="members.length === 0" role="status" class="state">暂无团队成员（数据源：组织人员名册只读端点）——</p>
      <ul v-else class="mt-list">
        <li v-for="row in members" :key="memberKey(row)">
          <router-link :to="'/app/org/person/' + String(row.id ?? '')">
            <span class="mt-name">{{ String(row.name ?? '—') }}</span>
            <span class="mt-meta">手机 {{ String(row.mobile ?? '—') }}</span>
            <span class="mt-meta">邮箱 {{ String(row.email ?? '—') }}</span>
            <span class="mt-meta">部门 {{ String(row.unitId ?? '—') }}</span>
          </router-link>
        </li>
      </ul>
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
import { computed } from 'vue'

/** R45 我的团队：成员走真实人员名册只读端点；出勤异常无专门数据源，按 R16c 诚实降级。 */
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
const membersLoadError = computed(() => {
  const e = membersQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reloadMembers(): void {
  void membersQuery.refetch()
}
</script>

<style scoped>
.my-team { padding: 20px; max-width: 1180px; margin: 0 auto; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h1 { font-size: 1.6rem; margin: 0 0 6px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.state { padding: 12px; opacity: .8; }
.state-error { color: #b42318; }
.mt-source { margin-top: 12px; opacity: .7; font-size: .85rem; }
.mt-list { list-style: none; padding: 0; margin: 0; }
.mt-list li { padding: 8px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
.mt-list a { display: flex; gap: 16px; flex-wrap: wrap; }
.mt-name { font-weight: 600; }
.mt-meta { opacity: .7; font-size: .85rem; }
</style>
