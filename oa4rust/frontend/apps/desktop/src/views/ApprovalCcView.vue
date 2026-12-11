<template>
  <div class="approval-cc page-shell" data-testid="approval-cc-view">
    <PageHeader title="抄送我的" subtitle="这里只列出抄送给我的待阅记录，审批办理请到待我审批。" />
    <section class="o2-card overview-section" role="region" aria-label="待阅概览">
      <div class="o2-panel-head"><h2>待阅概览</h2><span class="o2-panel-head__meta">待阅 {{ totalCount }} 条</span></div>
      <p class="cc-limit">标题、应用与流程按记录真字段显示；缺失时以破折号占位；本列表只含未处理的待阅记录，标记已读后将从列表移出。</p>
    </section>
    <section class="o2-card list-section" role="region" aria-label="待阅列表">
      <div class="o2-panel-head"><h2>{{ tab === 'pending' ? '待阅列表' : '抄送已办' }}</h2><span class="o2-panel-head__meta">共 {{ totalCount }} 条</span></div>
      <div class="cc-tabs" role="tablist" aria-label="抄送分类" data-testid="approval-cc-tabs">
        <button type="button" role="tab" class="cc-tab" :aria-selected="tab === 'pending'" :class="{ 'is-active': tab === 'pending' }" @click="switchTab('pending')">待阅</button>
        <button type="button" role="tab" class="cc-tab" :aria-selected="tab === 'done'" :class="{ 'is-active': tab === 'done' }" @click="switchTab('done')">抄送已办</button>
      </div>
      <div v-show="tab === 'pending'">
        <p v-if="query.isLoading.value" role="status" class="cc-state">加载中...</p>
        <div v-else-if="loadError" role="alert" class="cc-state cc-error"><span>{{ loadError }}</span><button type="button" class="o2-btn o2-btn--ghost" @click="reload">重试</button></div>
        <p v-else-if="!rows.length" role="status" class="cc-state">暂无待阅记录</p>
        <ul v-else class="cc-rows">
          <li v-for="row in rows" :key="row.id" class="cc-row" data-testid="approval-cc-row">
            <div class="cc-row-head">
              <span class="cc-title">标题：{{ readableTitle(row.title ?? '—', row.processName) }}</span>
              <span v-if="foldRawKeySubtext(row.title)" class="cc-title-raw">{{ foldRawKeySubtext(row.title) }}</span>
              <StatusTag :status="row.xread ? '已读' : '未读'" :labelMap="{ '已读': '已读', '未读': '未读' }" :toneMap="{ '已读': 'neutral', '未读': 'warning' }" />
            </div>
            <div class="cc-row-meta">
              <span class="cc-app">应用：{{ row.applicationName ?? '—' }}</span>
              <span class="cc-process">流程：{{ row.processName ?? '—' }}</span>
              <span class="cc-id">记录号：{{ row.id }}</span>
              <span class="cc-time">记录时间：{{ formatBusinessDateTime(row.createTime ?? row.updateTime ?? '—') }}</span>
            </div>
            <div class="cc-row-actions">
              <router-link class="o2-cta-link" :to="'/approval/detail/' + encodeURIComponent(String(row.id ?? ''))">查看详情 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
              <button type="button" class="o2-btn o2-btn--ghost cc-mark" :disabled="!!markingId" @click="markRead(row)">
                {{ markingId === row.id ? '标记中…' : '标记已读' }}
              </button>
            </div>
          </li>
        </ul>
        <p v-if="markError" role="alert" class="cc-state cc-error">{{ markError }}</p>
      </div>
      <div v-if="tab === 'done'" class="cc-done" data-testid="approval-cc-done">
        <p v-if="doneQuery.isLoading.value" role="status" class="cc-state">加载中...</p>
        <div v-else-if="doneLoadError" role="alert" class="cc-state cc-error"><span>{{ doneLoadError }}</span><button type="button" class="o2-btn o2-btn--ghost" @click="reloadDone">重试</button></div>
        <p v-else-if="!doneRows.length" role="status" class="cc-state">暂无抄送已办记录</p>
        <ul v-else class="cc-rows">
          <li v-for="row in doneRows" :key="row.id" class="cc-row" data-testid="approval-cc-done-row">
            <div class="cc-row-head">
              <span class="cc-title">标题：{{ readableTitle(row.title ?? '—', row.processName) }}</span>
              <StatusTag :status="doneStatusKey(row)" :labelMap="DONE_STATUS_LABELS" />
            </div>
            <div class="cc-row-meta">
              <span class="cc-app">应用：{{ row.applicationName ?? '—' }}</span>
              <span class="cc-process">流程：{{ row.processName ?? '—' }}</span>
              <span class="cc-id">记录号：{{ row.id }}</span>
              <span class="cc-time">完成时间：{{ formatBusinessDateTime(row.createTime ?? row.updateTime ?? '—') }}</span>
            </div>
          </li>
        </ul>
      </div>
    </section>
    <Pagination :page="activePage" :page-size="activePageSize" :total="totalCount" @update:page="onActivePageChange" @update:page-size="onActivePageSizeChange" />
    <section class="o2-card back-section" role="region" aria-label="返回审批">
      <h2>返回审批</h2>
      <p class="back-line">需要处理审批任务时，前往 <router-link class="o2-cta-link" to="/approval/todo">待我审批 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link></p>
    </section>
  </div>
</template>
<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, Pagination, StatusTag } from '@oa4rust/ui'
import { displayTodoTitle, foldRawKeySubtext, isRawProcessKey } from '../utils/processTitle'
import { formatBusinessDateTime } from '../utils/date'
import { describeListError } from './listQuery'
import { requireSuccess } from './envelopeGuard'
interface CcRow { id?: string; title?: string; applicationName?: string; processName?: string; createTime?: string; updateTime?: string; xread?: boolean }
/** t81：抄送已办行 = 后端 u2_read_list_row 的 17 个键（x_readcompleted 真源）；taskStatus 目前不返回，保留可选以便未来字段出现时仍走中文映射。 */
interface DoneRow { id?: string; title?: string; applicationName?: string; processName?: string; createTime?: string; updateTime?: string; taskStatus?: string }
const page = ref(1)
const pageSize = ref(20)
const query = useQuery({
  queryKey: ['r29', 'approval', 'cc', page.value, pageSize.value],
  queryFn: async () => {
    const response: any = requireSuccess(await approvalTaskService.listMyReads(page.value, pageSize.value))
    const list = response?.data?.data ?? response?.data ?? []
    const rows = (Array.isArray(list) ? list : []) as CcRow[]
    // 服务端信封是 {data,type,message,date,spent,size,count,position}，没有 total：总数优先取 count，再退 total，最后退本页行数。
    const rawTotal = response?.data?.count ?? response?.data?.total ?? response?.total
    const total = typeof rawTotal === 'number' && Number.isFinite(rawTotal) ? rawTotal : rows.length
    return { rows, total }
  },
  staleTime: 30_000,
})
const rows = computed<CcRow[]>(() => query.data.value?.rows ?? [])
const pendingTotal = computed<number>(() => query.data.value?.total ?? 0)
const loadError = computed(() => { const e = query.error.value; return e ? describeListError('待阅记录加载失败', e) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc'] }) }
/** t81：抄送已办页签，默认停在待阅；切到已办才发请求（enabled 守卫），不预拉。 */
const tab = ref<'pending' | 'done'>('pending')
const donePage = ref(1)
const donePageSize = ref(20)
const doneQuery = useQuery({
  queryKey: ['r29', 'approval', 'cc-done', donePage.value, donePageSize.value],
  enabled: computed(() => tab.value === 'done'),
  queryFn: async () => {
    const response: any = requireSuccess(await approvalTaskService.listMyReadCompleted(donePage.value, donePageSize.value))
    const list = response?.data?.data ?? response?.data ?? []
    const rows = (Array.isArray(list) ? list : []) as DoneRow[]
    const rawTotal = response?.data?.count ?? response?.data?.total ?? response?.total
    return { rows, total: typeof rawTotal === 'number' && Number.isFinite(rawTotal) ? rawTotal : rows.length }
  },
  staleTime: 30_000,
})
/** t81：已办总数走独立 count 端点（legacy_success 把数字放在信封 count 字段，data 是空数组），不把本页行数当总数。 */
const doneCountQuery = useQuery({
  queryKey: ['r29', 'approval', 'cc-done-count'],
  enabled: computed(() => tab.value === 'done'),
  queryFn: async () => {
    const response: any = requireSuccess(await approvalTaskService.countMyReadCompleted())
    const raw = response?.count ?? response?.data?.count
    const count = Number(raw)
    return Number.isFinite(count) ? count : 0
  },
  staleTime: 30_000,
})
const doneRows = computed<DoneRow[]>(() => doneQuery.data.value?.rows ?? [])
const doneTotal = computed<number>(() => doneCountQuery.data.value ?? doneQuery.data.value?.total ?? 0)
/** t81：页头「共 N 条」与分页器同源（R498 口径），总数随当前页签切换，待阅仍取信封 count。 */
const totalCount = computed<number>(() => (tab.value === 'pending' ? pendingTotal.value : doneTotal.value))
const doneLoadError = computed(() => { const e = doneQuery.error.value; return e ? describeListError('抄送已办加载失败', e) : '' })
function reloadDone(): void { void qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc-done'] }); void qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc-done-count'] }) }
function switchTab(next: 'pending' | 'done'): void { tab.value = next }
/** t81：已办行只可能出现英文枚举；统一经 StatusTag 的中文映射，未知值不直出。 */
const DONE_STATUS_LABELS: Record<string, string> = { completed: '已完成', complete: '已完成', done: '已完成', pending: '待处理', processing: '处理中', canceled: '已取消', cancelled: '已取消', rejected: '已退回' }
function doneStatusKey(row: DoneRow): string {
  const key = String(row.taskStatus ?? '').trim().toLowerCase()
  return key && DONE_STATUS_LABELS[key] ? key : 'completed'
}
const markingId = ref('')
const markError = ref('')
/** t79：标记已读。成功后重拉列表（后端把该记录移出待阅），失败读后端原文，不伪造成功。 */
async function markRead(row: CcRow): Promise<void> {
  if (markingId.value) return
  const id = String(row.id ?? '')
  if (!id) return
  markingId.value = id
  markError.value = ''
  try {
    const response: any = requireSuccess(await approvalTaskService.markCcRead(id))
    if (response?.data?.value !== true) throw new Error('后端未确认标记已读（value !== true）')
    await qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc'] })
  } catch (error) {
    markError.value = describeListError('标记已读失败', error)
  } finally {
    markingId.value = ''
  }
}
/** t81：分页器跟随当前页签，避免在已办页签里翻动隐藏的待阅列表。 */
const activePage = computed<number>(() => (tab.value === 'pending' ? page.value : donePage.value))
const activePageSize = computed<number>(() => (tab.value === 'pending' ? pageSize.value : donePageSize.value))
function onActivePageChange(next: number): void { if (tab.value === 'pending') page.value = next; else donePage.value = next }
function onActivePageSizeChange(size: number): void { if (tab.value === 'pending') { pageSize.value = size; page.value = 1 } else { donePageSize.value = size; donePage.value = 1 } }
/** 标题里可能拼进实例键（如「S3 运行闭环 work-…」）：按空白切词后交给 processTitle 判据，不另写键正则。 */
function readableTitle(title?: string, processName?: string): string {
  const kept = (String(title ?? '').match(/\S+/g) ?? []).filter((part) => !isRawProcessKey(part))
  return displayTodoTitle(kept.join(' ') || title, processName, '缺省名')
}

</script>
<style scoped>
/* 卡片 / 标题 / 胶囊 / CTA 一律消费 o2-design.css 与共享组件，本页只保留行布局。 */
.overview-section, .list-section, .back-section { margin-bottom: var(--space-3); }
.cc-limit { margin: 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
.back-section h2 { margin: 0 0 var(--space-1); font-size: var(--font-size-md); font-weight: var(--font-weight-semibold); }
.back-line { margin: 0; color: var(--ink-secondary); font-size: var(--font-size-sm); }
.cc-state { padding: var(--space-3); color: var(--ink-muted); font-size: var(--font-size-sm); }
.cc-error { display: flex; align-items: center; gap: var(--space-2); color: var(--color-error); }
.cc-rows { display: flex; flex-direction: column; gap: var(--space-2); margin: 0; padding: 0; list-style: none; }
.cc-row { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: var(--space-1) var(--space-3); padding: var(--space-3) var(--space-4); border: 1px solid var(--hairline); border-radius: var(--radius-md); background: var(--surface); transition: border-color var(--duration-fast) var(--ease-out), box-shadow var(--duration-fast) var(--ease-out); }
.cc-row:hover { border-color: var(--brand); box-shadow: var(--shadow-elev-1); }
.cc-row-head { display: flex; grid-column: 1; align-items: center; gap: var(--space-2); min-width: 0; }
.cc-title { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink); font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); }
.cc-title-raw { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink-muted); font-size: var(--font-size-xs); font-weight: 400; }
.cc-row-meta { display: flex; grid-column: 1; flex-wrap: wrap; gap: var(--space-1) var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.cc-row-actions { display: flex; grid-column: 2; grid-row: 1 / span 2; align-items: center; align-self: center; gap: var(--space-2); }
.cc-mark { white-space: nowrap; }
.cc-tabs { display: flex; gap: var(--space-1); margin: 0 0 var(--space-3); padding: 0 0 var(--space-1); border-bottom: 1px solid var(--hairline); }
.cc-tab { appearance: none; border: 1px solid transparent; border-radius: var(--radius-md) var(--radius-md) 0 0; background: transparent; padding: var(--space-1) var(--space-3); color: var(--ink-muted); font-size: var(--font-size-sm); cursor: pointer; }
.cc-tab:hover { color: var(--ink); }
.cc-tab.is-active { color: var(--brand); border-color: var(--hairline); border-bottom-color: var(--surface); background: var(--surface); font-weight: var(--font-weight-semibold); }
.cc-done { display: flex; flex-direction: column; gap: var(--space-2); }
@media (max-width: 720px) { .cc-row { grid-template-columns: minmax(0, 1fr); } .cc-row-actions { grid-column: 1; grid-row: auto; justify-self: start; } }
</style>
