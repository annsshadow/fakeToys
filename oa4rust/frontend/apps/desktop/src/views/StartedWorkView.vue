<template>
  <div class="started-work ai-page" data-testid="started-work-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>我发起的审批</h1>
        <p>只看我发起的事项：列表 + 当前节点 + 催办，同页闭环</p>
        <p class="todo-data-note" data-testid="started-work-data-note">数据源暂不提供当前节点名称，相关列以 — 显示。</p>
      </div>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>

    <div v-else class="started-work-master" data-testid="started-work-master">
      <section class="glass-card list-panel" data-testid="started-work-list">
        <h2>我发起的审批</h2>
        <form class="search-form" @submit.prevent="onSearch">
          <label class="sr-only" for="started-work-q">搜索事项标题</label>
          <input id="started-work-q" v-model="keyword" aria-label="搜索事项标题" placeholder="搜索事项标题" />
          <button type="submit" class="btn-sm">搜索</button>
        </form>
        <p v-if="worksQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="works.length === 0" class="state">暂无我发起的审批</p>
        <table v-else class="works-table">
          <thead>
            <tr><th>事项标题</th><th>当前节点</th><th>发起时间</th><th>操作</th></tr>
          </thead>
          <tbody>
            <tr v-for="(w, i) in filteredWorks" :key="String(w.id ?? w.workId ?? i)" data-testid="started-work-row">
              <td>{{ String(w.title ?? w.name ?? w.processName ?? "—") }}</td>
              <td data-testid="started-work-node">{{ String(w.currentActivity ?? w.activity ?? w.currentNode ?? w.nodeName ?? "—") }}</td>
              <td>{{ String(w.createTime ?? w.startTime ?? "—") }}</td>
              <td>
                <button type="button" class="btn-sm" :aria-label="'催办 ' + String(w.title ?? w.name ?? '')" @click="urge(w)">催办</button>
              </td>
            </tr>
          </tbody>
        </table>
      </section>

      <section class="glass-card node-panel" data-testid="started-work-urge">
        <h2>催办状态</h2>
        <template v-if="urgeStatus">
          <p class="state" role="status">{{ urgeStatus }}</p>
        </template>
        <p v-else class="state">从列表点击「催办」推进当前节点</p>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

/** R9 P2-03：我发起的审批 = 列表 + 当前节点 + 催办，一页一职责；数据全走 approvalTaskService。 */
const keyword = ref('')
const appliedKeyword = ref('')
const urgeStatus = ref('')

type StartedRow = Record<string, unknown>

function asRows(value: unknown): StartedRow[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as StartedRow[]) : []
}

const worksQuery = useQuery({
  queryKey: ['r9', 'approval', 'started'],
  queryFn: async () => {
    const response: any = await approvalTaskService.listStarted()
    return asRows(response)
  },
})
const works = computed(() => worksQuery.data.value ?? [])

// 筛选真实消费点：keyword 经 onSearch 写入 appliedKeyword，再由 matchKw 谓词决定列表。
const filteredWorks = computed(() => {
  const kw = appliedKeyword.value.trim().toLowerCase()
  return works.value.filter((w) => {
    const matchKw = !appliedKeyword.value || String(w.title ?? w.name ?? w.processName ?? '').toLowerCase().includes(kw)
    return matchKw
  })
})

const loadError = computed(() => {
  const e = worksQuery.error.value
  return e instanceof Error ? e.message : ''
})

function onSearch(): void {
  appliedKeyword.value = keyword.value.trim()
}

async function urge(work: StartedRow): Promise<void> {
  const id = String(work.id ?? work.workId ?? '')
  if (!id) {
    urgeStatus.value = '该事项缺少可催办标识'
    return
  }
  try {
    urgeStatus.value = '解析任务中...'
    const tasks = asRows(await approvalTaskService.listTaskByWork(id))
    const taskId = String(tasks[0]?.id ?? '')
    if (!taskId) {
      urgeStatus.value = '未找到可催办的当前任务节点'
      return
    }
    urgeStatus.value = '催办中...'
    await approvalTaskService.urgeTask(taskId)
    urgeStatus.value = '已催办：' + String(work.title ?? work.name ?? id)
  } catch {
    urgeStatus.value = '催办失败，请重试'
  }
}

function reload(): void {
  void worksQuery.refetch()
}
</script>
