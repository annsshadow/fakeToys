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
          <span class="o2-panel-head__meta">当前为前端筛选</span>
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
          <table class="o2-table works-table">
            <thead><tr><th>事项标题</th><th>当前节点</th><th>发起时间</th><th>操作</th></tr></thead>
            <tbody>
              <tr v-for="(w, i) in filteredWorks" :key="String(w.id ?? w.workId ?? i)" data-testid="started-work-row">
                <td>
                  <span class="work-title">{{ displayTodoTitle(String(w.title ?? w.name ?? w.processName ?? ''), String(w.processName ?? '')) }}</span>
                  <span v-if="foldRawKeySubtext(String(w.title ?? w.name ?? ''))" class="work-title-raw">{{ foldRawKeySubtext(String(w.title ?? w.name ?? '')) }}</span>
                </td>
                <td data-testid="started-work-node">{{ displayNodeName(w.currentActivity ?? w.activity ?? w.currentNode ?? w.nodeName) }}</td>
                <td>{{ String(w.createTime ?? w.startTime ?? "—") }}</td>
                <td><button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :aria-label="'催办 ' + displayTodoTitle(String(w.title ?? w.name ?? ''), String(w.processName ?? ''))" @click="urge(w)">催办</button></td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
      <section class="o2-card node-panel" data-testid="started-work-urge">
        <h2>催办状态</h2>
        <template v-if="urgeStatus"><p class="state" role="status">{{ urgeStatus }}</p></template>
        <p v-else class="state">从列表点击「催办」推进当前节点</p>
      </section>
    </div>
    <ConfirmDialog :open="confirmOpen" title="确认催办" :message="confirmMessage" confirm-text="确认催办" @confirm="doUrge" @cancel="confirmOpen = false" />
  </div>
</template>
<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { useRouter } from 'vue-router'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, AsyncState, EmptyState, ConfirmDialog } from '@oa4rust/ui'
import { requireSuccess, describeFailure } from './envelopeGuard'
import { displayTodoTitle, foldRawKeySubtext, isRawProcessKey } from '../utils/processTitle'
const keyword = ref('')
const appliedKeyword = ref('')
const urgeStatus = ref('')
const confirmOpen = ref(false)
const pendingWork = ref<StartedRow | null>(null)
type StartedRow = Record<string, unknown>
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
const qc = useQueryClient()
const router = useRouter()
function goStart(): void { void router.push('/approval/start') }
const worksQuery = useQuery({ queryKey: ['r9', 'approval', 'started'], queryFn: async () => requireSuccess(await approvalTaskService.listStarted()) })
const works = computed(() => asRows(worksQuery.data.value))
const filteredWorks = computed(() => { const kw = appliedKeyword.value.trim().toLowerCase(); return works.value.filter((w) => { const matchKw = !appliedKeyword.value || String(w.title ?? w.name ?? w.processName ?? '').toLowerCase().includes(kw); return matchKw }) })
const loadError = computed(() => { const e: any = worksQuery.error.value; return e instanceof Error ? e.message : '' })
const confirmMessage = computed(() => '将向「' + String(pendingWork.value?.title ?? pendingWork.value?.name ?? '该事项') + '」发起催办；服务端响应未确认前不计为成功。')
function onSearch(): void { appliedKeyword.value = keyword.value.trim() }
function urge(work: StartedRow): void { pendingWork.value = work; confirmOpen.value = true; urgeStatus.value = '催办待确认（服务端未确认）' }
async function doUrge(): Promise<void> {
  const work = pendingWork.value
  confirmOpen.value = false
  if (!work) return
  const id = String(work.id ?? work.workId ?? '')
  if (!id) { urgeStatus.value = '该事项缺少可催办标识（服务端未确认）'; return }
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
  } catch (error) { urgeStatus.value = describeFailure('催办失败', error) }
}
function reload(): void { void worksQuery.refetch() }
</script>
<style scoped>
.started-work{max-width:1100px;margin:0 auto}
.started-work-master{display:grid;grid-template-columns:minmax(0,2fr) minmax(240px,1fr);gap:var(--space-4);align-items:start}
/* 卡片 / 标题 / 检索条一律消费 o2-design.css 共享原语，本页只保留表格与布局胶水。 */
.table-wrap{overflow-x:auto}
.works-table{width:100%;border-collapse:collapse;font-size:13px}
.works-table th,.works-table td{padding:var(--space-3);border-bottom:1px solid var(--hairline);text-align:left;color:var(--ink-secondary)}
.state{padding:var(--space-4);text-align:center;color:var(--ink-muted)}
.sr-only{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0)}
.work-title{display:block}
.work-title-raw{display:block;font-size:12px;color:var(--ink-muted)}
@media(max-width:900px){.started-work-master{grid-template-columns:1fr}}
</style>
