<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="approval-done page-shell" data-testid="approval-done-view">
    <PageHeader title="我已办理" subtitle="只做一件事：查询历史办理结果与流转。审批处理在待办页完成。">
      <template #notice><NoticeBar tone="warn" text="数据源暂不提供办理结果，结果筛选暂不可用；流转记录仅在记录带有可对应的流程编号时加载。" /></template>
    </PageHeader>

    <form class="approval-done-filters o2-card o2-searchbar" data-testid="approval-done-filters" @submit.prevent>
      <span class="o2-searchbar__field">
        <label class="o2-searchbar__label" for="done-result-filter">按办理结果筛选</label>
        <select id="done-result-filter" v-model="resultFilter" aria-label="按办理结果筛选" :disabled="resultUnavailable" aria-disabled="true" title="数据源暂不提供办理结果">
          <option value="">全部结果</option><option value="通过">通过</option><option value="退回">退回</option><option value="其他">其他</option>
        </select>
      </span>
      <span class="o2-searchbar__field o2-searchbar__field--compact">
        <label class="o2-searchbar__label" for="done-time-order">按记录时间排序</label>
        <select id="done-time-order" v-model="timeOrder" aria-label="按办理时间排序">
          <option value="desc">时间倒序</option><option value="asc">时间正序</option>
        </select>
      </span>
      <span class="o2-searchbar__actions">
        <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" @click="onApplyResult" :disabled="resultUnavailable">应用结果</button>
        <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reload">刷新</button>
      </span>
      <p class="filter-note flow-readonly">数据源暂不提供办理结果，结果筛选暂不可用。</p>
    </form>

    <AsyncState :loading="query.isLoading.value" :error="loadError" @retry="reload" />
    <EmptyState v-if="!query.isLoading.value && !query.error.value && !visibleDone.length" title="暂无符合条件的已办记录" description="当前查询条件下没有可显示的已办事项。" />
    <ul v-else class="approval-done-list o2-list" data-testid="approval-done-list">
      <li v-for="row in visibleDone" :key="row.id" class="approval-done-row o2-card o2-list-row" data-testid="approval-done-row">
        <div class="o2-row-main">
          <div class="o2-row-title done-title">{{ readableTitle(row.title ?? '—', row.processName) }}</div>
          <div class="o2-row-sub">
            <span class="done-status"><StatusTag :status="String(row.taskStatus ?? '')" /></span>
            <span class="done-time">办理时间：{{ formatBusinessDateTime(row.completedTime ?? row.createTime ?? '—') }}</span>
            <span v-if="foldRawKeySubtext(row.title)" class="done-key-hint">{{ foldRawKeySubtext(row.title) }}</span>
          </div>
          <div class="o2-row-meta done-meta">
            <span>记录时间：{{ formatBusinessDateTime(row.createTime ?? '—') }}</span>
            <span>办理人：{{ row.creatorPerson ?? '—' }}</span>
            <span>应用：{{ applicationLabel(row) }}</span>
            <span>流程：{{ processLabel(row) }}</span>
            <span v-if="processRawHint(row)" class="done-key-hint">{{ processRawHint(row) }}</span>
            <span>流水号：{{ row.serial ?? '—' }}</span>
            <span>办理结果：—</span>
          </div>
        </div>
        <div class="o2-row-actions">
          <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" @click="openFlow(row)" :aria-label="'查看只读流转：' + (row.title ?? '记录')">查看流转</button>
        </div>
      </li>
    </ul>

    <!-- t391：已办历史是分页端点，此前写死 listDone(1, 20)，第 21 条起永远看不到。 -->
    <Pagination
      v-if="!query.isLoading.value && !query.error.value"
      :page="page"
      :page-size="pageSize"
      :total="totalCount"
      @update:page="onPageChange"
      @update:page-size="onPageSizeChange"
    />

    <section v-if="selectedFlow" class="approval-done-flow o2-card" data-testid="approval-done-flow" role="status">
      <h2>只读流转 · {{ selectedFlow?.title ?? '—' }}</h2>
      <p>记录时间：{{ formatBusinessDateTime(selectedFlow?.createTime ?? '—') }}</p>
      <p v-if="flowError" class="flow-readonly" role="alert">{{ flowError }}</p>
      <p v-else-if="!flowLogs.length" class="flow-readonly">暂无流转记录（已办记录与流转记录暂无法对应，数据源暂不提供映射）</p>
      <ol v-else class="flow-log-list">
        <li v-for="(log, i) in flowLogs" :key="String(log.id ?? i)" class="flow-row" data-testid="done-flow-log-row">
          <span class="flow-index">{{ i + 1 }}.</span>
          <span class="flow-action">{{ flowAction(log) }}</span>
          <span class="flow-person">办理人：{{ String(log.person ?? '').trim() || '—' }}</span>
          <span class="flow-time">
            <time v-if="log.createTime" :datetime="String(log.createTime)">{{ flowTime(log) }}</time>
            <template v-else>时间未知</template>
          </span>
          <span v-if="flowContent(log)" class="flow-content">意见：{{ flowContent(log) }}</span>
        </li>
      </ol>
      <p class="flow-readonly">只读展示，本页不提供审批/编辑操作。</p>
      <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="closeFlow">关闭</button>
    </section>
  </div>
</template>
<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { displayTodoTitle, foldRawKeySubtext, isRawProcessKey } from '../utils/processTitle'
import { formatBusinessDateTime } from '../utils/date'
import { PageHeader, NoticeBar, AsyncState, EmptyState, StatusTag, Pagination } from '@oa4rust/ui'
interface DoneRow { id?: string; job?: string; title?: string; startTime?: string; completedTime?: string; creatorPerson?: string; creatorIdentity?: string; creatorUnit?: string; application?: string; applicationName?: string; applicationAlias?: string; process?: string; processName?: string; serial?: string; person?: string; activityUnique?: string; taskStatus?: string; createTime?: string; updateTime?: string; work?: string; workId?: string }
const resultFilter = ref('')
const appliedResult = ref('')
const timeOrder = ref<'desc' | 'asc'>('desc')
const selectedFlow = ref<DoneRow | null>(null)
const resultUnavailable = ref(true)
const flowLogs = ref<Record<string, unknown>[]>([])
const flowError = ref('')
const page = ref(1)
const pageSize = ref(20)
const query = useQuery({
  queryKey: computed(() => ['r16', 'approval', 'done', page.value, pageSize.value]),
  queryFn: async () => {
    const response: any = await approvalTaskService.listDone(page.value, pageSize.value)
    const list = response?.data?.data ?? response?.data ?? []
    const rows = (Array.isArray(list) ? list : []) as DoneRow[]
    // legacy 信封的总数在顶层 count（ActionResult::legacy_success(data, count, position)）。
    const rawTotal = response?.data?.count ?? response?.data?.total ?? response?.total ?? response?.count
    const total = typeof rawTotal === 'number' && Number.isFinite(rawTotal) ? rawTotal : rows.length
    return { rows, total }
  },
  staleTime: 30_000,
})
const doneRows = computed<DoneRow[]>(() => query.data.value?.rows ?? [])
const totalCount = computed(() => query.data.value?.total ?? doneRows.value.length)
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
function statusLabel(status?: string): string { if (!status) return '—'; return status === 'completed' || status === 'approved' || status === '通过' ? '通过' : status === 'rejected' || status === '退回' ? '退回' : status }
function onApplyResult(): void { appliedResult.value = resultFilter.value }
const filteredDone = computed(() => { const rows = doneRows.value; return rows.filter((row) => { const matchResult = !appliedResult.value || statusLabel(row.taskStatus) === appliedResult.value || String(row.taskStatus ?? '') === appliedResult.value; return matchResult }) })
const sortedDone = computed(() => { const rows = [...filteredDone.value]; const order = timeOrder.value; return rows.sort((a, b) => { const left = String(a.completedTime ?? a.createTime ?? ''); const right = String(b.completedTime ?? b.createTime ?? ''); return order === 'asc' ? left.localeCompare(right) : right.localeCompare(left) }) })
const visibleDone = computed(() => sortedDone.value)
const loadError = computed(() => { const e = query.error.value; return e instanceof Error ? e.message : '' })
function flowJobId(row: DoneRow): string { return String(row.job ?? row.work ?? row.workId ?? '') }
function openFlow(row: DoneRow): void {
  selectedFlow.value = row; flowLogs.value = []; flowError.value = ''
  const jobId = flowJobId(row); if (!jobId) return
  void approvalTaskService.listFlowLog(jobId).then((response: any) => { const list = response?.data?.data ?? response?.data ?? []; flowLogs.value = Array.isArray(list) ? list : [] }).catch((e: any) => { flowError.value = e instanceof Error ? e.message : '流转日志加载失败' })
}
function closeFlow(): void { selectedFlow.value = null }
/** 流转行动作：后端 action 已中文化；缺省用环节名，两者皆空才回落标题。 */
function flowAction(log: Record<string, unknown>): string {
  const action = String(log.action ?? '').trim()
  if (action) return action
  const activity = String(log.activityName || log.activity || '').trim()
  if (activity) return activity
  const title = String(log.title ?? '').trim()
  return title || '动作未知'
}
/** 流转行时间：服务端时间截到分钟；缺值如实说未知，不伪造时间。 */
function flowTime(log: Record<string, unknown>): string {
  const raw = String(log.createTime ?? '').trim()
  return raw ? formatBusinessDateTime(raw) : '时间未知'
}
/** 流转行意见：后端 content 原文；空值返回空串，模板据此整段隐藏。 */
function flowContent(log: Record<string, unknown>): string {
  return String(log.content ?? '').trim()
}
function reload(): void { void query.refetch() }
/** 标题里可能拼进实例键（如「S3 运行闭环 work-…」）：按空白切词后交给 processTitle 判据，不另写键正则。 */
function readableTitle(title?: string, processName?: string): string {
  const kept = (String(title ?? '').match(/\S+/g) ?? []).filter((part) => !isRawProcessKey(part))
  return displayTodoTitle(kept.join(' ') || title, processName, '缺省名')
}
/** 裸 UUID 形态的流程标识（后端历史行把 UUID 同时写进 process 与 processName）。 */
const UUID_LIKE = /^[0-9a-f]{8}-[0-9a-f]{4}-/i
/** 流程名是机器键（裸 UUID）或与 process 字段同值时，不能占据主文案。 */
function isRawProcessName(row: DoneRow): boolean {
  const raw = String(row.processName ?? '').trim()
  return Boolean(raw) && (UUID_LIKE.test(raw) || raw === String(row.process ?? ''))
}
function processLabel(row: DoneRow): string {
  return isRawProcessName(row) ? '—' : String(row.processName || '') || '—'
}
/** 机器键原值只进灰字副文本（processTitle 折叠：流程 · 尾号）。 */
function processRawHint(row: DoneRow): string {
  const raw = String(row.processName ?? '').trim()
  return isRawProcessName(row) ? foldRawKeySubtext(raw) || raw : ''
}
const APPROVAL_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }
/** 应用/流程机器键展示：已知键映射中文，空串与缺失统一破折号，未知与中文原值原样。 */
function displayApprovalName(raw?: string): string {
  const value = String(raw ?? '')
  const key = value.trim().toLowerCase()
  if (!key) return '—'
  return APPROVAL_NAME_LABELS[key] ?? value
}
/** 应用列：保留原空串兜底，再走机器键中文化。 */
function applicationLabel(row: DoneRow): string {
  return displayApprovalName(row.applicationName || '—')
}

</script>
<style scoped>
.approval-done{display:grid;gap:var(--space-4);max-width:1180px;margin:0 auto}
.approval-done-filters{margin:0}
.o2-searchbar__field--compact{flex:0 0 180px}
.filter-note{flex:1 0 100%;margin:0;font-size:12px;color:var(--ink-muted)}
.done-key-hint{color:var(--ink-muted);font-size:12px}
.approval-done-list{display:grid;gap:var(--space-3)}
.approval-done-row{display:grid;grid-template-columns:minmax(0,1fr) auto;align-items:start;gap:var(--space-2) var(--space-4);padding:var(--space-3) var(--space-4)}
.approval-done-row .o2-row-main{grid-column:1;display:flex;flex-direction:column;align-items:stretch;gap:var(--space-2);min-width:0}
.approval-done-row .o2-row-title{flex:none;min-height:0;overflow:visible;white-space:normal;text-overflow:clip}
.approval-done-row .o2-row-sub{grid-column:auto;align-items:center;gap:var(--space-1) var(--space-3);min-width:0}
.approval-done-row .o2-row-meta{grid-column:auto;min-width:0}
.approval-done-row .o2-row-meta > span{min-width:0;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.approval-done-row .o2-row-actions{grid-column:2;grid-row:1;align-self:start}
.done-title{font-weight:600;color:var(--ink)}
.done-time{white-space:nowrap;font-variant-numeric:tabular-nums}
.done-meta,.flow-readonly{font-size:12px;color:var(--ink-muted)}
.approval-done-flow{padding:var(--space-4)}
.flow-row{display:flex;flex-wrap:wrap;align-items:baseline;gap:2px 10px}
.flow-index{color:var(--ink-muted);font-variant-numeric:tabular-nums}
.flow-content{flex-basis:100%;color:var(--ink-secondary)}
</style>
