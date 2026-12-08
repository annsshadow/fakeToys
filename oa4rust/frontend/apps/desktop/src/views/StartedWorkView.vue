<template>
  <div class="started-work" data-testid="started-work-view">
    <PageHeader title="我发起的审批" subtitle="只看我发起的事项：列表 + 当前节点 + 催办，同页闭环">
      <template #notice><NoticeBar tone="info" text="数据源暂不提供当前节点名称，相关列以 — 显示；催办结果以服务端实际响应为准，未确认前不显示成功。" /></template>
    </PageHeader>
    <AsyncState :error="loadError" @retry="reload" />
    <div v-if="!loadError" class="started-work-master" data-testid="started-work-master">
      <section class="o2-card list-panel" data-testid="started-work-list">
        <h2>我发起的审批</h2>
        <form class="search-form" @submit.prevent="onSearch">
          <label class="sr-only" for="started-work-q">搜索事项标题</label>
          <input id="started-work-q" v-model="keyword" aria-label="搜索事项标题" placeholder="搜索事项标题" />
          <button type="submit" class="btn-sm">搜索</button>
          <span class="filter-hint">当前为前端筛选</span>
        </form>
        <p v-if="worksQuery.isLoading.value" class="state">加载中...</p>
        <EmptyState v-else-if="works.length === 0" title="暂无我发起的审批" description="发起流程后会出现在这里。" />
        <div v-else class="table-wrap">
          <table class="works-table">
            <thead><tr><th>事项标题</th><th>当前节点</th><th>发起时间</th><th>操作</th></tr></thead>
            <tbody>
              <tr v-for="(w, i) in filteredWorks" :key="String(w.id ?? w.workId ?? i)" data-testid="started-work-row">
                <td>{{ String(w.title ?? w.name ?? w.processName ?? "—") }}</td>
                <td data-testid="started-work-node">{{ String(w.currentActivity ?? w.activity ?? w.currentNode ?? w.nodeName ?? "—") }}</td>
                <td>{{ String(w.createTime ?? w.startTime ?? "—") }}</td>
                <td><button type="button" class="btn-sm" :aria-label="'催办 ' + String(w.title ?? w.name ?? '')" @click="urge(w)">催办</button></td>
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
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, AsyncState, EmptyState, ConfirmDialog } from '@oa4rust/ui'
import { requireSuccess, describeFailure } from './envelopeGuard'
const keyword = ref('')
const appliedKeyword = ref('')
const urgeStatus = ref('')
const confirmOpen = ref(false)
const pendingWork = ref<StartedRow | null>(null)
type StartedRow = Record<string, unknown>
function asRows(value: unknown): StartedRow[] { const list = (value as any)?.data?.data ?? (value as any)?.data ?? value; return Array.isArray(list) ? (list as StartedRow[]) : [] }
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
  const qc = useQueryClient()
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
.started-work{padding:var(--spacing-page);max-width:1100px;margin:0 auto}
.started-work-master{display:grid;grid-template-columns:minmax(0,2fr) minmax(240px,1fr);gap:var(--space-4);align-items:start}
.o2-card{padding:var(--space-4);background:var(--surface);border:1px solid var(--hairline);border-radius:var(--radius-card)}
.list-panel h2,.node-panel h2{margin:0 0 var(--space-3);font-size:16px;color:var(--ink)}
.search-form{display:flex;flex-wrap:wrap;gap:var(--space-2);margin-bottom:var(--space-3)}
.search-form input{flex:1;min-width:180px;padding:var(--space-2) var(--space-3);border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--surface-2);color:var(--ink)}
.filter-hint{font-size:12px;color:var(--ink-muted);align-self:center}
.table-wrap{overflow-x:auto}
.works-table{width:100%;border-collapse:collapse;font-size:13px}
.works-table th,.works-table td{padding:var(--space-3);border-bottom:1px solid var(--hairline);text-align:left;color:var(--ink-secondary)}
.state{padding:var(--space-4);text-align:center;color:var(--ink-muted)}
.btn-sm{padding:var(--space-2) var(--space-3);border:1px solid var(--hairline);border-radius:var(--radius-sm);background:var(--brand);color:var(--surface);cursor:pointer}
.sr-only{position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0,0,0,0)}
@media(max-width:900px){.started-work-master{grid-template-columns:1fr}}
</style>
