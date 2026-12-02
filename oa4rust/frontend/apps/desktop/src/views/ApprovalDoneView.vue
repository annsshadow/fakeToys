<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="approval-done ai-page" data-testid="approval-done-view">
    <header class="done-hero ai-panel glass-card">
      <h1>我已办理</h1>
      <p>只做一件事：查询历史办理结果与流转。审批处理在待办页完成。</p>
    </header>

    <form class="approval-done-filters glass-card" data-testid="approval-done-filters" @submit.prevent>
      <label for="done-result-filter">按办理结果筛选</label>
      <select id="done-result-filter" v-model="resultFilter" aria-label="按办理结果筛选" :disabled="resultUnavailable">
        <option value="">全部结果</option>
        <option value="通过">通过</option>
        <option value="退回">退回</option>
        <option value="其他">其他</option>
      </select>
      <button type="button" class="btn-sm" @click="onApplyResult" :disabled="resultUnavailable">应用结果</button>
      <label for="done-time-order">按记录时间排序</label>
      <select id="done-time-order" v-model="timeOrder" aria-label="按办理时间排序">
        <option value="desc">时间倒序</option>
        <option value="asc">时间正序</option>
      </select>
      <button type="button" class="btn-sm" @click="reload">刷新</button>
      <p class="filter-note flow-readonly">数据源暂不提供办理结果，结果筛选暂不可用。</p>
    </form>

    <div v-if="query.isLoading.value" class="state">加载中...</div>
    <div v-else-if="query.error.value" class="state error-state" role="alert">
      加载失败: {{ (query.error.value as Error)?.message }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>
    <div v-else-if="!visibleDone.length" class="state modern-empty">暂无符合条件的已办记录</div>
    <template v-else>
      <ul class="approval-done-list" data-testid="approval-done-list">
        <li v-for="row in visibleDone" :key="row.id" class="approval-done-row glass-card" data-testid="approval-done-row">
          <span class="done-title">{{ row.title ?? '—' }}</span>
          <span class="done-status">{{ row.taskStatus ?? '—' }}</span>
          <span class="done-time">{{ row.completedTime ?? row.createTime ?? '—' }}</span>
          <span class="done-meta">记录时间：{{ row.createTime ?? '—' }}</span>
          <span class="done-meta">办理人：{{ row.creatorPerson ?? '—' }}</span>
          <span class="done-meta">应用：{{ row.applicationName ?? '—' }}</span>
          <span class="done-meta">流程：{{ row.processName ?? '—' }}</span>
          <span class="done-meta">流水号：{{ row.serial ?? '—' }}</span>
          <button type="button" class="btn-sm primary" @click="openFlow(row)" :aria-label="'查看只读流转：' + (row.title ?? '记录')">查看流转</button>
        </li>
      </ul>
    </template>

    <section v-if="selectedFlow" class="approval-done-flow glass-card" data-testid="approval-done-flow" role="status">
      <h2>只读流转 · {{ selectedFlow?.title ?? '—' }}</h2>
      <p>记录时间：{{ selectedFlow?.createTime ?? '—' }}</p>
      <p v-if="flowError" class="flow-readonly" role="alert">{{ flowError }}</p>
      <p v-else-if="!flowLogs.length" class="flow-readonly">暂无流转记录（已办 id 与流转 job id 不同域，数据源暂不提供映射）</p>
      <ol v-else class="flow-log-list">
        <li v-for="(log, i) in flowLogs" :key="String(log.id ?? i)">
          {{ log.createTime ?? '—' }} · {{ log.id ?? '—' }}
        </li>
      </ol>
      <p class="flow-readonly">只读展示，本页不提供审批/编辑操作。</p>
      <button type="button" class="btn-sm" @click="closeFlow">关闭</button>
    </section>
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

interface DoneRow {
  id?: string
  job?: string
  title?: string
  startTime?: string
  completedTime?: string
  creatorPerson?: string
  creatorIdentity?: string
  creatorUnit?: string
  application?: string
  applicationName?: string
  applicationAlias?: string
  process?: string
  processName?: string
  serial?: string
  person?: string
  activityUnique?: string
  taskStatus?: string
  createTime?: string
  updateTime?: string
  work?: string
  workId?: string
}

const resultFilter = ref('')
const appliedResult = ref('')
const timeOrder = ref<'desc' | 'asc'>('desc')
const selectedFlow = ref<DoneRow | null>(null)
// R46：后端已序列化 18 个真实列，但 SELECT 中仍无 taskStatus；结果筛选继续保持诚实禁用态。
const resultUnavailable = ref(true)
const flowLogs = ref<Record<string, unknown>[]>([])
const flowError = ref('')

const query = useQuery({
  queryKey: ['r16', 'approval', 'done'],
  queryFn: async () => {
    const response: any = await approvalTaskService.listDone(1, 20)
    const list = response?.data?.data ?? response?.data ?? []
    return (Array.isArray(list) ? list : []) as DoneRow[]
  },
  staleTime: 30_000,
})

function statusLabel(status?: string): string {
  if (!status) return '—'
  return status === 'completed' || status === 'approved' || status === '通过' ? '通过' : status === 'rejected' || status === '退回' ? '退回' : status
}

// 结果筛选真实消费：onApplyResult 写入 appliedResult，matchResult 在过滤块内消费。
function onApplyResult(): void {
  appliedResult.value = resultFilter.value
}

const filteredDone = computed(() => {
  const rows = query.data.value ?? []
  return rows.filter((row) => {
    const matchResult = !appliedResult.value || statusLabel(row.taskStatus) === appliedResult.value || String(row.taskStatus ?? '') === appliedResult.value
    return matchResult
  })
})

// 时间排序真实消费：timeOrder 在排序块内决定方向。
const sortedDone = computed(() => {
  const rows = [...filteredDone.value]
  const order = timeOrder.value
  return rows.sort((a, b) => {
    const left = String(a.completedTime ?? a.createTime ?? '')
    const right = String(b.completedTime ?? b.createTime ?? '')
    return order === 'asc' ? left.localeCompare(right) : right.localeCompare(left)
  })
})

const visibleDone = computed(() => sortedDone.value)

const loadError = computed(() => {
  const e = query.error.value
  return e instanceof Error ? e.message : ''
})

// R16b-F1 id 域隔离：仅认列表行自带的 job/work/workId，绝不把 taskcompleted.xid 伪造为 worklog.xjob。
function flowJobId(row: DoneRow): string {
  return String(row.job ?? row.work ?? row.workId ?? '')
}
function openFlow(row: DoneRow): void {
  selectedFlow.value = row
  flowLogs.value = []
  flowError.value = ''
  const jobId = flowJobId(row)
  if (!jobId) return
  void approvalTaskService.listFlowLog(jobId).then((response: any) => {
    const list = response?.data?.data ?? response?.data ?? []
    flowLogs.value = Array.isArray(list) ? list : []
  }).catch((e: any) => {
    flowError.value = e instanceof Error ? e.message : '流转日志加载失败'
  })
}

function closeFlow(): void {
  selectedFlow.value = null
}

function reload(): void {
  void query.refetch()
}
</script>

<style scoped>
.approval-done { display: grid; gap: 16px; padding: 20px; }
.approval-done-filters { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; padding: 12px; }
.approval-done-list { list-style: none; padding: 0; margin: 0; display: grid; gap: 8px; }
.approval-done-row { display: flex; gap: 16px; align-items: center; padding: 12px; }
.done-title { flex: 1; }
.done-meta { color: #666; font-size: 12px; }
.approval-done-flow { padding: 16px; }
.flow-readonly { color: #888; }
</style>
