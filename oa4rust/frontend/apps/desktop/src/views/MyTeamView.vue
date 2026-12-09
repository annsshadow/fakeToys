<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="page-shell my-team" data-testid="my-team-view">
    <PageHeader title="我的团队" subtitle="当前登录人真实归属的成员视图" />
    <NoticeBar tone="info" text="成员来自团队归属权威端点 GET /org/team/members（按当前登录人的 leader_id / team_name 过滤）；维护走 POST/DELETE /org/team/members 与 PUT /org/team/leader：二次确认、失败展示后端真实原因、成功后按服务器权威态刷新；无归属显示空态，绝不回退全量名册，字段缺失以 — 占位。" />
    <section class="o2-card mt-overview" role="region" aria-label="名册概览">
      <h2>名册概览</h2>
      <p>数据源：团队归属权威端点 GET /org/team/members；字段按 id/name/mobile/email/unitId 列名取值，缺失以 — 占位。</p>
      <p>负责人标识（leader_id，会话身份）：{{ leaderId || '未设置' }}</p>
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
                <td class="o2-cell-actions">
                  <router-link class="o2-btn o2-btn--ghost o2-btn--sm" :to="'/org/person/' + String(row.id ?? '')">查看 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
                  <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="writeBusy" @click="requestLeader(row)">设为负责人</button>
                  <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="writeBusy" @click="requestRemove(row)">移出团队</button>
                </td>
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
          <span class="o2-panel-head__meta">POST/DELETE /org/team/members · PUT /org/team/leader</span>
        </div>
        <p class="mt-gap" role="note">写路由已由后端注册（u2_router.rs）。非管理员只能维护自己的团队：团队归属键是 leader_id（负责人会话身份），team_name 仅作显示名；加入不会抢占其他团队的人。写操作需二次确认，失败展示后端真实原因，成功后按服务器权威态重新拉取成员。</p>
        <div class="mt-add">
          <label class="mt-add__label" for="mt-add-person">人员标识（x_org_person.id）</label>
          <input id="mt-add-person" v-model="addPersonId" placeholder="输入人员 id 后加入团队" :disabled="writeBusy" />
          <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="writeBusy" @click="requestAdd">加入团队</button>
        </div>
        <div v-if="pending" class="mt-confirm" data-testid="mt-write-confirm" role="alertdialog" aria-label="确认团队写操作">
          <p>{{ pending.label }}</p>
          <div class="mt-confirm__actions">
            <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="writeBusy" @click="confirmWrite">确认</button>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="writeBusy" @click="cancelWrite">取消</button>
          </div>
        </div>
        <p v-if="writeError" class="mt-write-error" data-testid="mt-write-error" role="alert">{{ writeError }}</p>
        <p v-if="writeNotice" class="mt-write-notice" data-testid="mt-write-notice" role="status">{{ writeNotice }}</p>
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
/** 团队权威端点返回 ActionResult 信封 { type:'success', data:{ members, attendanceExceptions } }；字段缺失回退空数组，绝不回退全量名册。 */
function asMembers(value: unknown): Row[] {
  const data = (value as any)?.data
  const list = (data as any)?.members ?? (Array.isArray(data) ? data : (value as any)?.members)
  return Array.isArray(list) ? (list as Row[]) : []
}
function memberKey(row: Row): string { return String(row.id ?? row.unique ?? row.name ?? '—') }
const membersQuery = useQuery({ queryKey: ['r45', 'org', 'my-team'], queryFn: async () => asMembers(await orgPersonService.teamMembers()) })
const members = computed(() => membersQuery.data.value ?? [])
const leaderId = computed(() => String(members.value[0]?.leaderId ?? ''))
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

// 团队写操作：先入确认态，确认后才真调后端；失败保留确认态便于重试，成功后按服务器权威态刷新。
type PendingWrite = { kind: 'add' | 'remove' | 'leader'; label: string; personList?: string[]; newLeaderId?: string }
const addPersonId = ref('')
const pending = ref<PendingWrite | null>(null)
const writeBusy = ref(false)
const writeError = ref('')
const writeNotice = ref('')
function resetWriteFeedback(): void { writeError.value = ''; writeNotice.value = '' }
function requestAdd(): void {
  const personId = addPersonId.value.trim()
  resetWriteFeedback()
  if (!personId) { writeError.value = '请输入要加入团队的人员标识'; return }
  pending.value = { kind: 'add', label: '确认把 ' + personId + ' 加入当前团队？', personList: [personId] }
}
function requestRemove(row: Row): void {
  const personId = String(row.id ?? '').trim()
  resetWriteFeedback()
  if (!personId) { writeError.value = '该成员缺少人员标识，无法移出团队'; return }
  pending.value = { kind: 'remove', label: '确认把 ' + String(row.name ?? personId) + ' 移出团队？', personList: [personId] }
}
function requestLeader(row: Row): void {
  const personId = String(row.id ?? '').trim()
  resetWriteFeedback()
  if (!personId) { writeError.value = '该成员缺少人员标识，无法设为负责人'; return }
  pending.value = { kind: 'leader', label: '确认把 ' + String(row.name ?? personId) + ' 设为团队负责人？', newLeaderId: personId }
}
function cancelWrite(): void { pending.value = null }
async function confirmWrite(): Promise<void> {
  const action = pending.value
  if (!action || writeBusy.value) return
  writeBusy.value = true
  resetWriteFeedback()
  try {
    if (action.kind === 'add') {
      const response = (await orgPersonService.addTeamMembers(action.personList ?? [])) as any
      const added = Number(response?.data?.added ?? 0)
      const skipped = Number(response?.data?.skipped ?? 0)
      writeNotice.value = '已加入 ' + added + ' 人' + (skipped ? '，跳过 ' + skipped + ' 人（已属其他团队或不存在）' : '')
      addPersonId.value = ''
    } else if (action.kind === 'remove') {
      const response = (await orgPersonService.removeTeamMembers(action.personList ?? [])) as any
      writeNotice.value = '已移出 ' + Number(response?.data?.removed ?? 0) + ' 人'
    } else {
      const response = (await orgPersonService.setTeamLeader(action.newLeaderId ?? '')) as any
      writeNotice.value = '负责人已更新：' + String(response?.data?.previousLeaderId ?? '未设置') + ' → ' + String(response?.data?.leaderId ?? action.newLeaderId)
    }
    pending.value = null
    // 成功后按服务器权威态刷新，不用本地拼接冒充结果。
    await membersQuery.refetch()
  } catch (error) {
    // 保留 pending 便于重试；错误直接展示后端真实原因（guardEnvelope 抛出的 ApiError.message）。
    writeError.value = error instanceof Error ? error.message : String(error)
  } finally {
    writeBusy.value = false
  }
}
</script>
<style scoped>
.my-team { max-width: 1180px; margin: 0 auto; }
.mt-overview, .mt-members, .mt-attendance { margin-bottom: var(--space-3); }
.mt-maintenance { margin-top: var(--space-4); padding-top: var(--space-3); border-top: 1px solid var(--hairline); }
.mt-maintenance h3 { margin: 0; font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); }
.mt-gap { margin: 0 0 var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.mt-maintenance-actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
.mt-add { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); margin-bottom: var(--space-3); }
.mt-add__label { font-size: var(--font-size-xs); color: var(--ink-muted); }
.mt-add input { min-width: 220px; }
.mt-confirm { margin: 0 0 var(--space-3); padding: var(--space-2) var(--space-3); border: 1px solid var(--hairline); border-radius: 8px; }
.mt-confirm p { margin: 0 0 var(--space-2); font-size: var(--font-size-sm); }
.mt-confirm__actions { display: flex; gap: var(--space-2); }
.mt-write-error { margin: 0 0 var(--space-3); color: #b42318; font-size: var(--font-size-xs); }
.mt-write-notice { margin: 0 0 var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
</style>
