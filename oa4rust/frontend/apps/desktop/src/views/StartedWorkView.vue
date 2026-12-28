<template>
  <div class="started-work page-shell" data-testid="started-work-view">
    <PageHeader title="我发起的审批" subtitle="只看我发起的事项：列表 + 当前节点 + 催办，同页闭环">
      <template #notice><NoticeBar tone="info" text="数据源只提供活动标识，不提供节点中文名，无法识别的标识以 — 显示；催办结果以服务端实际响应为准，未确认前不显示成功。" /></template>
    </PageHeader>
    <AsyncState :error="loadError" @retry="reload" />
    <div v-if="!loadError" class="started-work-master" data-testid="started-work-master">
      <section class="o2-card list-panel" data-testid="started-work-list">
        <div class="o2-panel-head">
          <h2>我发起的审批</h2>
          <span class="o2-panel-head__meta">搜索当前页 · 点击标题查看进度</span>
        </div>
        <form class="o2-searchbar" @submit.prevent="onSearch">
          <span class="o2-searchbar__field">
            <label class="o2-searchbar__label" for="started-work-q">搜索事项标题</label>
            <input id="started-work-q" v-model="keyword" aria-label="搜索事项标题" placeholder="搜索事项标题" />
          </span>
          <span class="o2-searchbar__actions">
            <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
          </span>
        </form>
        <p v-if="worksQuery.isLoading.value" class="state">加载中...</p>
        <EmptyState v-else-if="works.length === 0" title="暂无我发起的审批" description="发起流程后会出现在这里。" action-label="去发起流程" @action="goStart" />
        <div v-else class="table-wrap">
          <DataTable :columns="startedColumns" :rows="filteredWorks" :row-key="startedRowKey" :row-attrs="startedRowAttrs" empty-text="没有匹配的事项">
            <template #cell-title="{ row: w }">
              <button type="button" class="work-title" @click="showHistory(w)">{{ readableStartedTitle(String(w.title ?? w.name ?? w.processName ?? ''), String(w.processName ?? '')) }}</button>
              <span v-if="foldRawKeySubtext(String(w.title ?? w.name ?? ''))" class="work-title-raw">{{ foldRawKeySubtext(String(w.title ?? w.name ?? '')) }}</span>
            </template>
            <template #cell-node="{ row: w }">
              <span data-testid="started-work-node">{{ displayNodeName(w.currentActivity ?? w.activity ?? w.currentNode ?? w.nodeName) }}</span>
            </template>
            <template #cell-createTime="{ row: w }">
              {{ formatBusinessDateTime(w.createTime ?? w.startTime ?? '') || '—' }}
            </template>
            <template #cell-status="{ row: w }">
              <span data-testid="started-work-status">{{ statusLabel(workStatusOf(w)) }}</span>
            </template>
            <template #actions="{ row: w }">
              <div class="row-actions">
                  <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :aria-label="'催办 ' + readableStartedTitle(String(w.title ?? w.name ?? ''), String(w.processName ?? ''))" :disabled="isWorkTerminal(w) || urgeBusy" :title="isWorkCompleted(w) ? '已完成，无需催办' : undefined" @click="urge(w)">催办</button>
                  <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :aria-label="'撤回 ' + readableStartedTitle(String(w.title ?? w.name ?? ''), String(w.processName ?? ''))" :disabled="isWorkTerminal(w) || retractBusy" :title="isWorkTerminal(w) ? '事项已结束，不能撤回' : undefined" @click="askRetract(w)">撤回</button>
                  <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :aria-label="'终止 ' + readableStartedTitle(String(w.title ?? w.name ?? ''), String(w.processName ?? ''))" :disabled="isWorkTerminal(w) || terminateBusy" :title="isWorkTerminal(w) ? '事项已结束，不能终止' : undefined" @click="askTerminate(w)">终止</button>
                  <span v-if="isWorkCompleted(w)" class="work-status-hint" data-testid="started-work-urge-blocked">已完成，无需催办</span>
                  <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :aria-label="'抄送 ' + readableStartedTitle(String(w.title ?? w.name ?? ''), String(w.processName ?? ''))" @click="openCc(w)">抄送</button>
              </div>
            </template>
          </DataTable>
          <p v-if="retractStatus" class="state" role="status" data-testid="started-work-retract-status">{{ retractStatus }}</p>
          <p v-if="terminateStatus" class="state" role="status" data-testid="started-work-terminate-status">{{ terminateStatus }}</p>
        </div>
        <Pagination v-if="total !== null && total > 0" :page="page" :page-size="pageSize" :total="total"
          @update:page="page = $event" @update:page-size="pageSize = $event; page = 1" />
      </section>
      <section class="o2-card node-panel" data-testid="started-work-urge">
        <h2>审批进度</h2>
        <template v-if="selectedWork">
          <strong>{{ selectedWork.title }}</strong>
          <p v-if="historyLoading" role="status">正在加载流转记录…</p>
          <p v-else-if="historyError" role="alert">{{ historyError }}</p>
          <p v-else-if="!history.length">暂无流转记录</p>
          <ol v-else class="history">
            <li v-for="event in history" :key="String(event.id)">
              <strong>{{ event.action }}</strong> · {{ event.person }}
              <time>{{ formatBusinessDateTime(event.createTime) }}</time>
              <p v-if="event.content && event.content !== event.action">{{ event.content }}</p>
            </li>
          </ol>
        </template>
        <p v-else class="state">点击事项标题查看处理意见和流转时间。</p>
        <template v-if="urgeStatus"><p class="state" role="status">{{ urgeStatus }}</p></template>
      </section>
    </div>
    <div v-if="ccOpen" class="o2-drawer-backdrop" @click="closeCc"></div>
    <div v-if="ccOpen" class="o2-card o2-drawer-panel cc-drawer" data-testid="started-work-cc" role="dialog" aria-label="抄送人员">
      <button type="button" class="o2-drawer-close" aria-label="关闭抄送面板" @click="closeCc">×</button>
      <h2>抄送：{{ ccWorkTitle }}</h2>
      <p class="state cc-target">选择人员后确认，写入待阅记录；已在抄送中的人不会重复写入；未关联登录账号的人会被跳过。</p>
      <OrganizationSelector v-model="ccSelected" :types="['person']" :searcher="searchCcPersons" :disabled="ccBusy" placeholder="搜索姓名后勾选要抄送的人" />
      <p v-if="ccStatus" class="state cc-status" role="status" data-testid="started-work-cc-status">{{ ccStatus }}</p>
      <div class="cc-actions">
        <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="ccBusy" @click="submitCc">{{ ccBusy ? '提交中…' : '确认抄送' }}</button>
        <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="closeCc">取消</button>
      </div>
    </div>
    <ConfirmDialog :open="confirmOpen" title="确认催办" :message="confirmMessage" confirm-text="确认催办" :busy="urgeBusy" @confirm="doUrge" @cancel="confirmOpen = false" />
    <ConfirmDialog :open="retractOpen" title="确认撤回" :message="retractMessage" confirm-text="确认撤回" tone="danger" :busy="retractBusy" @confirm="doRetract" @cancel="retractOpen = false" />
    <ConfirmDialog :open="terminateOpen" title="确认终止" :message="terminateMessage" confirm-text="确认终止" tone="danger" :busy="terminateBusy" @confirm="doTerminate" @cancel="terminateOpen = false" />
  </div>
</template>
<script setup lang="ts">
import { approvalTaskService, orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { useRouter } from 'vue-router'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, AsyncState, EmptyState, ConfirmDialog, OrganizationSelector, DataTable, Pagination, type OrganizationSelectorItem, type TableColumn } from '@oa4rust/ui'
import { unwrapPage } from '../utils/pageEnvelope'
import { requireSuccess, describeFailure } from './envelopeGuard'
import { displayTodoTitle, foldRawKeySubtext, isRawProcessKey } from '../utils/processTitle'
import { formatBusinessDateTime } from '../utils/date'
import { taskStatusText as statusLabel } from '../utils/taskStatus'
const keyword = ref('')
const appliedKeyword = ref('')
const urgeStatus = ref('')
const confirmOpen = ref(false)
const pendingWork = ref<StartedRow | null>(null)
type StartedRow = Record<string, unknown>
const startedColumns: TableColumn[] = [
  { key: 'title', label: '事项标题' },
  { key: 'node', label: '当前节点' },
  { key: 'createTime', label: '发起时间' },
  { key: 'status', label: '状态' },
]
function startedRowKey(w: StartedRow, index: number): string { return String(w.id ?? w.workId ?? index) }
function startedRowAttrs(): Record<string, string> { return { 'data-testid': 'started-work-row' } }
function asRows(value: unknown): StartedRow[] { const list = (value as any)?.data?.data ?? (value as any)?.data ?? value; return Array.isArray(list) ? (list as StartedRow[]) : [] }
// 数据源只给活动标识（如 start / s3-process-* / UUID），不给节点中文名：已知标识映射为可读名，
// 其余机器标识一律不直出，无中文的英文 token 也不进主视觉。
const NODE_LABELS: Record<string, string> = { start: '起始环节', end: '结束环节' }
function displayNodeName(value: unknown): string {
  const raw = String(value ?? '').trim()
  if (!raw) return '—'
  const known = NODE_LABELS[raw.toLowerCase()]
  if (known) return known
  if (isRawProcessKey(raw) || !/[\u4e00-\u9fa5]/.test(raw)) return '—'
  return raw
}
/** t241：标题里可能拼进实例键（如「S3 运行闭环 work-…」）：按空白切词后交给 processTitle 判据，不另写键正则。 */
function readableStartedTitle(title?: string, processName?: string): string {
  const kept = (String(title ?? '').match(/\S+/g) ?? []).filter((part) => !isRawProcessKey(part))
  return displayTodoTitle(kept.join(' ') || title, processName)
}
// t162：work_status 只回 completed / pending / 空串；中文字典唯一来源是 utils/taskStatus.ts，本页不建第二份。
function workStatusOf(w: StartedRow): string { return String(w.workStatus ?? w.work_status ?? '') }
function isWorkCompleted(w: StartedRow): boolean { return workStatusOf(w).trim().toLowerCase() === 'completed' }
const qc = useQueryClient()
const router = useRouter()
function goStart(): void { void router.push('/approval/start') }
const page = ref(1)
const pageSize = ref(20)
const worksQuery = useQuery({ queryKey: computed(() => ['r9', 'approval', 'started', page.value, pageSize.value]), queryFn: async () => requireSuccess(await approvalTaskService.listStarted(page.value, pageSize.value)) })
const total = computed(() => unwrapPage<StartedRow>(worksQuery.data.value).total)
const selectedWork = ref<StartedRow | null>(null)
const history = ref<StartedRow[]>([])
const historyError = ref('')
const historyLoading = ref(false)
let historyRequest = 0
async function showHistory(work: StartedRow): Promise<void> {
  const request = ++historyRequest
  selectedWork.value = work
  historyLoading.value = true
  historyError.value = ''
  history.value = []
  try {
    const response = requireSuccess(await approvalTaskService.listFlowLog(String(work.id ?? work.workId)))
    if (request === historyRequest) history.value = asRows(response)
  } catch (error) {
    if (request === historyRequest) historyError.value = describeFailure('流转记录加载失败', error)
  } finally {
    if (request === historyRequest) historyLoading.value = false
  }
}
const works = computed(() => asRows(worksQuery.data.value))
const filteredWorks = computed(() => { const kw = appliedKeyword.value.trim().toLowerCase(); return works.value.filter((w) => { const matchKw = !appliedKeyword.value || String(w.title ?? w.name ?? w.processName ?? '').toLowerCase().includes(kw); return matchKw }) })
const loadError = computed(() => { const e: any = worksQuery.error.value; return e instanceof Error ? e.message : '' })
const confirmMessage = computed(() => '将向「' + String(pendingWork.value?.title ?? pendingWork.value?.name ?? '该事项') + '」发起催办；服务端响应未确认前不计为成功。')
function onSearch(): void { appliedKeyword.value = keyword.value.trim() }

// 撤回：只接真实动作 POST /work/v3/retract（见 note
// docs/work/cross/notes/2026-12-19-013-approval-actions-batch1.md）。
// v2 的 retract/rollback/terminate 是空壳，不给它们做按钮。
const retractOpen = ref(false)
// 防重（t485）：确认框在首个 await 前关闭，但同一 tick 内连点仍会重入（DOM 未重渲染）
// → 会重复 POST retract。busy 旗标挡住重入。
const retractBusy = ref(false)
const pendingRetractWork = ref<StartedRow | null>(null)
const retractStatus = ref('')
const retractMessage = computed(() => '将撤回「' + String(pendingRetractWork.value?.title ?? pendingRetractWork.value?.name ?? '该事项') + '」当前的活动任务；服务端确认前不计为成功。')
function askRetract(work: StartedRow): void {
  if (isWorkTerminal(work)) { retractStatus.value = '该事项已结束，不能撤回'; return }
  pendingRetractWork.value = work
  retractOpen.value = true
  retractStatus.value = '撤回待确认（服务端未确认）'
}
async function doRetract(): Promise<void> {
  if (retractBusy.value) return
  const work = pendingRetractWork.value
  retractOpen.value = false
  if (!work) return
  // t105 M10：先校验标识再置 busy；否则早退会把 busy 永久卡在 true。
  const id = String(work.id ?? work.workId ?? '')
  if (!id) { retractStatus.value = '该事项缺少可撤回标识（服务端未确认）'; return }
  retractBusy.value = true
  try {
    retractStatus.value = '解析任务中（服务端未确认）...'
    const tasks = asRows(requireSuccess(await approvalTaskService.listTaskByWork(id)))
    const taskIds = tasks.map((t) => String(t.id ?? '')).filter(Boolean)
    if (taskIds.length === 0) { retractStatus.value = '未找到可撤回的活动任务（服务端未确认）'; return }
    retractStatus.value = '撤回请求已发出，等待服务端确认...'
    const response = requireSuccess(await approvalTaskService.retractTasks(taskIds)) as { data?: Record<string, unknown> }
    const payload = (response?.data ?? response) as Record<string, unknown>
    const retracted = Number(payload?.retracted ?? NaN)
    void qc.invalidateQueries({ queryKey: ['r9', 'approval', 'started'] })
    void qc.invalidateQueries({ queryKey: ['r14', 'workbench', 'todo'] })
    retractStatus.value = Number.isFinite(retracted) ? `服务端已确认撤回 ${retracted} 条任务` : '服务端已确认撤回'
  } catch (error) { retractStatus.value = describeFailure('撤回失败', error) } finally { retractBusy.value = false }
}
// 终止：POST /work/{id}/terminate（processing routes.rs:52 → lib.rs work_v2_id_terminate：
// 会话门 + u4_require_actor(creator) + work_actions 状态机 + 同事务写 x_work 与 x_record）。
// surface 的 /work/v2/{id}/terminate 是空壳，不用。
const terminateOpen = ref(false)
const pendingTerminateWork = ref<StartedRow | null>(null)
const terminateStatus = ref('')
const terminateBusy = ref(false)
const terminateMessage = computed(() => `将终止「${String(pendingTerminateWork.value?.title ?? pendingTerminateWork.value?.name ?? '该事项')}」整个流程；终止后不可恢复，服务端确认前不计为成功。`)
// 终态（已完成/已终止/已撤回/已取消）只读：与后端 work_actions 同口径。按钮可见性只是 UX，真门在服务端。
function isWorkTerminal(w: StartedRow): boolean {
  if (isWorkCompleted(w)) return true
  return ['terminated', 'retracted', 'cancelled', 'rejected', 'rerouted'].includes(workStatusOf(w).trim().toLowerCase())
}
function askTerminate(work: StartedRow): void {
  if (isWorkTerminal(work)) { terminateStatus.value = '该事项已结束，不能终止'; return }
  pendingTerminateWork.value = work
  terminateOpen.value = true
  terminateStatus.value = '终止待确认（服务端未确认）'
}
async function doTerminate(): Promise<void> {
  if (terminateBusy.value) return
  const work = pendingTerminateWork.value
  terminateOpen.value = false
  if (!work) return
  const id = String(work.id ?? work.workId ?? '')
  if (!id) { terminateStatus.value = '该事项缺少可终止标识（服务端未确认）'; return }
  terminateBusy.value = true
  terminateStatus.value = '终止请求已发出，等待服务端确认...'
  try {
    const response = requireSuccess(await approvalTaskService.terminateWork(id)) as { data?: Record<string, unknown> }
    const payload = (response?.data ?? response) as Record<string, unknown>
    const nextStatus = String(payload?.workStatus ?? payload?.work_status ?? 'terminated')
    const target = works.value.find((w) => String(w.id ?? w.workId ?? '') === id)
    if (target) target.workStatus = nextStatus
    void qc.invalidateQueries({ queryKey: ['r9', 'approval', 'started'] })
    void qc.invalidateQueries({ queryKey: ['r14', 'workbench', 'todo'] })
    terminateStatus.value = `服务端已确认终止：${String(work.title ?? work.name ?? id)}`
  } catch (error) {
    terminateStatus.value = describeFailure('终止失败', error)
  } finally {
    terminateBusy.value = false
  }
}
function urge(work: StartedRow): void { pendingWork.value = work; confirmOpen.value = true; urgeStatus.value = '催办待确认（服务端未确认）' }
// 防重（t105 M11）：确认框在首个 await 前关闭，但同一 tick 连点仍会重入；
// urgeBusy 同时驱动列表按钮 disabled 与确认框 busy。
const urgeBusy = ref(false)
async function doUrge(): Promise<void> {
  if (urgeBusy.value) return
  const work = pendingWork.value
  confirmOpen.value = false
  if (!work) return
  const id = String(work.id ?? work.workId ?? '')
  if (!id) { urgeStatus.value = '该事项缺少可催办标识（服务端未确认）'; return }
  urgeBusy.value = true
  try {
    urgeStatus.value = '解析任务中（服务端未确认）...'
    const tasks = asRows(requireSuccess(await approvalTaskService.listTaskByWork(id)))
    const taskId = String(tasks[0]?.id ?? '')
    if (!taskId) { urgeStatus.value = '未找到可催办的当前任务节点（服务端未确认）'; return }
    urgeStatus.value = '催办请求已发出，等待服务端确认...'
    requireSuccess(await approvalTaskService.urgeTask(taskId))
    void qc.invalidateQueries({ queryKey: ['r9', 'approval', 'started'] })
    void qc.invalidateQueries({ queryKey: ['r14', 'workbench', 'todo'] })
    urgeStatus.value = '服务端已确认催办：' + String(work.title ?? work.name ?? id)
  } catch (error) { urgeStatus.value = describeFailure('催办失败', error) } finally { urgeBusy.value = false }
}
function reload(): void { void worksQuery.refetch() }
// t76：抄送写入口。读端 /approval/cc 的 queryKey 为 ['r29','approval','cc',page,size]，写成功后按前缀失效。
const ccOpen = ref(false)
const ccWork = ref<StartedRow | null>(null)
const ccSelected = ref<OrganizationSelectorItem[]>([])
const ccBusy = ref(false)
const ccStatus = ref('')
const ccWorkTitle = computed(() => displayTodoTitle(String(ccWork.value?.title ?? ccWork.value?.name ?? ''), String(ccWork.value?.processName ?? ''), '该事项'))
function openCc(work: StartedRow): void {
  ccWork.value = work
  ccSelected.value = []
  ccStatus.value = ''
  ccOpen.value = true
}
function closeCc(): void {
  if (ccBusy.value) return
  ccOpen.value = false
}
// 人员来源统一走 orgPersonService（视图不直连 api）；关键字交给后端过滤。
async function searchCcPersons(_type: string, keyword: string): Promise<OrganizationSelectorItem[]> {
  const rows = asRows(requireSuccess(await orgPersonService.searchPeople({ name: keyword.trim() }, 1, 20)))
  return rows.flatMap((row) => {
    const id = String(row.id ?? row.unique ?? '')
    if (!id) return []
    return [{
      id,
      name: String(row.name ?? row.userName ?? '未命名人员'),
      type: 'person' as const,
      unitId: row.unitId != null ? String(row.unitId) : undefined,
      mobile: row.mobile != null ? String(row.mobile) : undefined,
      email: row.email != null ? String(row.email) : undefined,
    }]
  })
}
/** 被跳过人员姓名：最多列 5 个，超出折叠为「等 N 人」。 */
function ccNameList(names: string[]): string {
  const shown = names.slice(0, 5).join('、')
  return names.length > 5 ? shown + ` 等 ${names.length} 人` : shown
}
/** 抄送结果文案：created/existed/unresolved 三态，unresolved>0 时明确说明被跳过。 */
function ccResultText(created: number, existed: number, unresolved: number, names: string[]): string {
  const who = names.length ? `（${ccNameList(names)}）` : ''
  if (created > 0) {
    return `已抄送 ${created} 人` + (existed > 0 ? `（${existed} 人此前已在抄送中）` : '') + (unresolved > 0 ? `；${unresolved} 人未关联登录账号，已跳过` + who : '')
  }
  if (unresolved > 0) {
    return `未新增抄送：${unresolved} 人未关联登录账号，已跳过` + who + (existed > 0 ? `；${existed} 人此前已在抄送中` : '')
  }
  return `未新增抄送（${existed} 人此前已在抄送中）`
}
async function submitCc(): Promise<void> {
  if (ccBusy.value) return
  const work = ccWork.value
  if (!work) return
  const workId = String(work.id ?? work.workId ?? '')
  if (!workId) { ccStatus.value = '该事项缺少可抄送标识，无法提交'; return }
  const personList = ccSelected.value.map((item) => String(item.id))
  if (personList.length === 0) { ccStatus.value = '请先选择要抄送的人员'; return }
  ccBusy.value = true
  ccStatus.value = '提交中，等待服务端确认…'
  try {
    const response = requireSuccess(await approvalTaskService.addCcPersons(workId, personList)) as { data?: Record<string, unknown> }
    const payload = (response?.data ?? response) as Record<string, unknown>
    if (payload?.value !== true) throw new Error(String(payload?.message ?? '服务端未确认抄送结果'))
    const created = Array.isArray(payload.createdList) ? payload.createdList.length : 0
    const existed = Array.isArray(payload.existList) ? payload.existList.length : 0
    // t179：未关联登录账号的人会被后端跳过（unresolvedList），必须如实告知，不能再报「未新增抄送（0 人）」。
    const unresolvedList: unknown[] = Array.isArray(payload.unresolvedList) ? payload.unresolvedList : []
    const selectedSnapshot = ccSelected.value.slice()
    const unresolvedNames = unresolvedList.map((entry) => {
      const id = String((entry as Record<string, unknown>)?.id ?? entry ?? '')
      return selectedSnapshot.find((item) => String(item.id) === id)?.name ?? id
    })
    ccStatus.value = ccResultText(created, existed, unresolvedList.length, unresolvedNames)
    ccSelected.value = []
    void qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc'] })
  } catch (error) {
    ccStatus.value = describeFailure('抄送失败', error)
  } finally {
    ccBusy.value = false
  }
}
</script>
<style scoped>
.started-work{max-width:1100px;margin:0 auto}
.started-work-master{display:grid;grid-template-columns:minmax(0,2fr) minmax(240px,1fr);gap:var(--space-4);align-items:start}
/* 卡片 / 标题 / 检索条一律消费 o2-design.css 共享原语，本页只保留表格与布局胶水。 */
.table-wrap{overflow-x:auto}
.state{padding:var(--space-4);text-align:center;color:var(--ink-muted)}
.sr-only{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0)}
.work-title{display:block;border:0;background:none;padding:0;color:var(--brand);text-align:left;font:inherit;cursor:pointer}
.work-title:hover{text-decoration:underline}
.history{padding-left:var(--space-4);overflow-wrap:anywhere}
.history li{padding:var(--space-2) 0;border-bottom:1px solid var(--hairline)}
.history time{display:block;font-size:var(--font-size-xs);color:var(--ink-muted)}
.history p{margin:var(--space-1) 0}
.work-title-raw{display:block;font-size:12px;color:var(--ink-muted)}
.row-actions{display:flex;flex-wrap:wrap;gap:var(--space-1)}
.work-status-hint{font-size:12px;color:var(--ink-muted);align-self:center}
.cc-target{margin:0}
.cc-actions{display:flex;gap:var(--space-2)}
@media(max-width:900px){.started-work-master{grid-template-columns:1fr}}
</style>
