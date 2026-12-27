<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="page-shell my-team" data-testid="my-team-view">
    <PageHeader title="我的团队" subtitle="当前登录人真实归属的成员视图" />
    <NoticeBar tone="info" text="成员来自你的团队归属，只有你能维护自己团队；添加、移出与转移负责人都会二次确认，失败时显示系统给出的原因，成功后按最新成员刷新；无归属时显示空态，不会回退到全量名册，字段缺失以 — 占位。" />
    <section class="o2-card mt-overview" role="region" aria-label="名册概览">
      <h2>名册概览</h2>
      <p>本页数据来自团队名册；缺失字段以 — 占位。</p>
      <p data-testid="mt-leader-precondition">设为负责人的前提是：该成员已关联登录账号，且你本人是本团队负责人或管理员。</p>
      <p>负责人：{{ leaderId || '未设置' }}</p>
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
        <EmptyState v-if="members.length === 0" title="暂无团队成员" description="当前登录人未关联团队归属；数据源：团队名册" />
        <DataTable
          v-else-if="filtered.length > 0"
          :columns="memberColumns"
          :rows="paged"
          :row-key="memberKey"
          :table-attrs="{ class: 'mt-table' }"
        >
          <template #cell-name="{ row }"><span class="o2-cell-strong">{{ String(row.name ?? '—') }}</span></template>
          <template #cell-mobile="{ row }">{{ String(row.mobile ?? '—') }}</template>
          <template #cell-email="{ row }">{{ String(row.email ?? '—') }}</template>
          <template #cell-unit="{ row }">{{ unitLabel(row) }}</template>
          <template #actions="{ row }">
            <router-link class="o2-btn o2-btn--ghost o2-btn--sm" :to="'/org/person/' + String(row.id ?? '')">查看 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="writeBusy || !isLinked(row)" :title="isLinked(row) ? undefined : '该成员未关联登录账号，无法成为负责人'" @click="requestLeader(row)">设为负责人</button>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="writeBusy" @click="requestRemove(row)">移出团队</button>
          </template>
        </DataTable>
        <EmptyState v-else title="没有匹配的团队成员" />
        <Pagination :page="page" :page-size="pageSize" :total="filtered.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </AsyncState>
      <div class="mt-maintenance" data-testid="mt-member-maintenance">
        <div class="o2-panel-head">
          <h3>成员维护</h3>
          <span class="o2-panel-head__meta">写操作需二次确认</span>
        </div>
        <p class="mt-gap" role="note">非管理员只能维护自己的团队；加入他人团队不会把对方成员抢占过来。写操作需二次确认，失败时显示系统给出的原因，成功后重新拉取成员。</p>
        <div class="mt-add">
          <label class="mt-add__label" for="mt-add-person">人员编号</label>
          <input id="mt-add-person" v-model="addPersonId" placeholder="输入人员编号后加入团队" :disabled="writeBusy" />
          <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="writeBusy" @click="requestAdd">加入团队</button>
        </div>
        <div v-if="pending" class="mt-confirm" data-testid="mt-write-confirm" role="alertdialog" aria-label="确认团队写操作">
          <p>{{ pending.label }}</p>
          <div class="mt-confirm__actions">
            <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="writeBusy" @click="confirmWrite">确认</button>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="writeBusy" @click="cancelWrite">取消</button>
          </div>
        </div>
        <p v-if="writeError" class="mt-write-error" data-testid="mt-write-error" role="alert">{{ writeError }}<span v-if="writeErrorRaw" class="mt-write-raw">（系统返回：{{ writeErrorRaw }}）</span></p>
        <p v-if="leaderErrorLink" class="mt-write-link" data-testid="mt-write-directory-link"><router-link to="/org/directory">前往通讯录关联登录账号</router-link></p>
        <p v-if="writeNotice" class="mt-write-notice" data-testid="mt-write-notice" role="status">{{ writeNotice }}</p>
        <div class="mt-maintenance-actions">
          <router-link class="o2-btn o2-btn--ghost o2-btn--sm" to="/org/directory">前往通讯录维护人员</router-link>
          <router-link class="o2-btn o2-btn--ghost o2-btn--sm" to="/org/accounts">前往账号管理</router-link>
        </div>
      </div>
    </section>
    <section class="o2-card mt-attendance" role="region" aria-label="出勤异常摘要">
      <div class="o2-panel-head">
        <h2>出勤异常摘要</h2>
        <span class="o2-panel-head__meta">非正常状态计为异常</span>
      </div>
      <AsyncState :loading="attendanceQuery.isLoading.value" :error="attendanceLoadError" @retry="reloadAttendance">
        <EmptyState v-if="attendanceExceptions.length === 0" title="近 30 天无出勤异常" description="考勤明细里没有非正常状态的记录" />
        <DataTable
          v-else
          :columns="attendanceColumns"
          :rows="attendanceExceptions"
          :row-key="(row) => String(row.id ?? row.date + '-' + row.personId)"
          :table-attrs="{ class: 'mt-attendance-table' }"
          :row-attrs="() => ({ 'data-testid': 'mt-attendance-row' })"
        >
          <template #cell-date="{ row }">{{ String(row.date ?? '—') }}</template>
          <template #cell-personId="{ row }">{{ String(row.personId ?? '—') }}</template>
          <template #cell-status="{ row }"><StatusTag :status="attendanceStatusKey(row)" :label-map="ATTENDANCE_LABELS" :tone-map="ATTENDANCE_TONES" /></template>
        </DataTable>
      </AsyncState>
    </section>
  </div>
</template>
<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination, StatusTag, DataTable } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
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
const serverLeaderId = computed(() => String(members.value.find((row) => String(row.leaderId ?? '').trim())?.leaderId ?? ''))
const confirmedLeaderId = ref('')
const leaderId = computed(() => confirmedLeaderId.value || serverLeaderId.value)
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
// 团队成员行不含登录账号列：读一次登录账号清单，按后端 resolve_team_leader 的同一口径
// （person 列，或 mobile/email）判断成员是否已关联；清单为空或加载失败时不前置禁用，交给后端错误引导。
const accountsQuery = useQuery({ queryKey: ['r45', 'org', 'login-accounts'], queryFn: async () => asRows(await orgPersonService.listLoginAccounts()) })
const loginAccounts = computed(() => accountsQuery.data.value ?? [])
function normKey(value: unknown): string { return String(value ?? '').trim().toLowerCase() }
function isLinked(row: Row): boolean {
  const accounts = loginAccounts.value
  if (accounts.length === 0) return true
  const person = normKey(row.person)
  if (person) return accounts.some((a) => [a.uniqueId, a.unique, a.name, a.id].some((v) => normKey(v) === person))
  const mobile = normKey(row.mobile)
  const email = normKey(row.email)
  return accounts.some((a) => (mobile !== '' && normKey(a.mobile) === mobile) || (email !== '' && normKey(a.email) === email))
}
const searchInput = ref(''); const appliedSearch = ref(''); const page = ref(1); const pageSize = ref(20)
function onSearch(): void { appliedSearch.value = searchInput.value.trim(); page.value = 1 }
function clearSearch(): void { searchInput.value = ''; appliedSearch.value = ''; page.value = 1 }
const filtered = computed(() => { const q = appliedSearch.value.toLowerCase(); return q ? members.value.filter((row) => [row.name, row.mobile, row.email].some((v) => String(v ?? '').toLowerCase().includes(q))) : members.value })
const totalPages = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize.value)))
const paged = computed(() => filtered.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
const memberColumns: TableColumn[] = [
  { key: 'name', label: '姓名' },
  { key: 'mobile', label: '手机' },
  { key: 'email', label: '邮箱' },
  { key: 'unit', label: '部门' },
]
const attendanceColumns: TableColumn[] = [
  { key: 'date', label: '日期' },
  { key: 'personId', label: '人员' },
  { key: 'status', label: '状态' },
]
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
const writeErrorRaw = ref('')
const leaderErrorLink = ref(false)
const writeNotice = ref('')
function resetWriteFeedback(): void { writeError.value = ''; writeErrorRaw.value = ''; leaderErrorLink.value = false; writeNotice.value = '' }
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

/** 负责人写失败：把后端英文实现细节分类成可执行中文；原文由调用方另附一行，不吞掉。 */
function leaderErrorText(error: unknown): string {
  const raw = error instanceof Error ? error.message : String(error)
  const text = raw.toLowerCase()
  if ((error as { status?: number } | null)?.status === 403 || text.includes('forbidden') || text.includes('exceptionaccessdenied')) {
    return '你当前不是团队负责人，无法转移负责人；只有本团队负责人可以操作。'
  }
  if (text.includes('cannot be mapped to auth_person.unique_id')) {
    return '该成员未关联登录账号，无法成为负责人；请先到通讯录人员详情里「关联登录账号」。'
  }
  if (text.includes('must be a member of the team')) {
    return '该成员不在本团队，请先加入团队再设为负责人。'
  }
  if (text.includes('must differ from leaderid')) {
    return '该成员已经是负责人，无需重复设置。'
  }
  return '操作失败：' + raw
}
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
      confirmedLeaderId.value = String(response?.data?.leaderId ?? action.newLeaderId ?? '')
    }
    pending.value = null
    // 成功后按服务器权威态刷新，不用本地拼接冒充结果。
    await membersQuery.refetch()
    confirmedLeaderId.value = ''
  } catch (error) {
    confirmedLeaderId.value = ''
    // 保留 pending 便于重试；负责人写失败时翻译成可执行中文并保留原文，其余写操作仍直出后端原因。
    const raw = error instanceof Error ? error.message : String(error)
    if (action.kind === 'leader') {
      const hint = leaderErrorText(error)
      writeError.value = hint
      writeErrorRaw.value = hint === '操作失败：' + raw ? '' : raw
      leaderErrorLink.value = raw.toLowerCase().includes('cannot be mapped to auth_person.unique_id')
    } else {
      writeError.value = raw
    }
  } finally {
    writeBusy.value = false
  }
}

// 出勤异常摘要：真实考勤明细端点；只把非正常状态计为异常，normal（含数字别名 1，
// 与考勤页既有口径一致）不计入。状态经 StatusTag 中文化，绝不直出英文枚举。
const ATTENDANCE_LABELS: Record<string, string> = { normal: '正常', '1': '正常', late: '迟到', '2': '迟到', init: '初始化', nonesign: '未签到', other: '其他异常' }
const ATTENDANCE_TONES: Record<string, string> = { normal: 'success', '1': 'success', late: 'warn', '2': 'warn', init: 'neutral', nonesign: 'warn', other: 'danger' }
function attendanceStatus(row: Row): string { return String(row.status ?? '').trim().toLowerCase() }
function attendanceStatusKey(row: Row): string { const s = attendanceStatus(row); return ATTENDANCE_LABELS[s] ? s : 'other' }
function isAttendanceException(row: Row): boolean { const s = attendanceStatus(row); return s !== 'normal' && s !== '1' }
const attendanceQuery = useQuery({
  queryKey: ['r45', 'org', 'team-attendance'],
  queryFn: async () => asRows(await orgPersonService.listTeamAttendanceExceptions()),
})
const attendanceExceptions = computed(() => (attendanceQuery.data.value ?? []).filter(isAttendanceException))
const attendanceLoadError = computed(() => { const e = attendanceQuery.error.value; return e instanceof Error ? e.message : '' })
function reloadAttendance(): void { void attendanceQuery.refetch() }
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
.mt-write-error { margin: 0 0 var(--space-3); color: var(--color-danger); font-size: var(--font-size-xs); }
.mt-write-notice { margin: 0 0 var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.mt-write-raw { color: var(--ink-muted); }
.mt-write-link { margin: 0 0 var(--space-3); font-size: var(--font-size-xs); }
</style>
