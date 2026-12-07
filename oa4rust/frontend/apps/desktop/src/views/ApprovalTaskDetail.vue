<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="approval-detail ai-page" data-testid="approval-task-detail-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>审批任务详情</h1>
        <p>任务 {{ taskId || '—' }} · 基本信息 → 表单/附件 → 流转记录 → 办理</p>
      </div>
      <router-link class="btn-sm" to="/app/approval/todo">返回待办</router-link>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>
    <div v-else-if="query.isLoading.value" class="state">加载中...</div>
    <template v-else>
      <section class="glass-card detail-section" data-testid="task-basic">
        <h2>任务基本信息</h2>
        <p class="data-note" data-testid="task-detail-data-note">数据源不提供应用名称、流程名称、创建时间，相关字段以—显示</p>
        <dl class="kv">
          <dt>任务 ID</dt><dd>{{ taskId }}</dd>
          <dt>标题</dt><dd>{{ basic.title ?? '—' }}</dd>
          <dt>当前环节</dt><dd>{{ basic.activity ?? '—' }}</dd>
          <dt>处理人</dt><dd>{{ basic.person ?? '—' }}</dd>
          <dt>任务状态</dt><dd>{{ basic.task_status ?? '—' }}</dd>
          <dt>开始时间</dt><dd>{{ basic.start_time ?? '—' }}</dd>
          <dt>截止时间</dt><dd>{{ basic.end_time ?? '—' }}</dd>
          <dt>工作编号</dt><dd>{{ basic.work ?? '—' }}</dd>
        </dl>
      </section>

      <section class="glass-card detail-section" data-testid="task-form-attachments">
        <h2>表单与附件</h2>
        <div v-if="formLoading" class="state">表单加载中...</div>
        <div v-else-if="formError" class="state error-state" role="alert">{{ formError }}</div>
        <form v-else-if="formFields.length" @submit.prevent>
          <label v-for="field in formFields" :key="field.key" class="form-field">
            <span>{{ field.label }}</span>
            <input v-model="formValues[field.key]" :aria-label="field.label" />
          </label>
        </form>
        <p v-else class="state">该任务暂无结构化表单字段，审批动作仍可提交处理意见。</p>
        <h3>附件</h3>
        <p v-if="attachmentsQuery.isError.value" class="state error-state" role="alert">附件加载失败，可重试刷新。</p>
        <p v-else-if="attachments.length === 0" class="state">暂无附件</p>
        <ul v-else class="detail-list">
          <li v-for="(file, i) in attachments" :key="i">
            <a v-if="fileUrl(file)" :href="fileUrl(file)" :download="fileName(file)">{{ fileName(file) }}</a>
            <span v-else class="no-link">{{ fileName(file) }}（暂无下载链接）</span>
          </li>
        </ul>
      </section>

      <section class="glass-card detail-section" data-testid="task-flow-log">
        <h2>流转记录</h2>
        <p v-if="flowLogs.length === 0" class="state">暂无流转记录</p>
        <ol v-else class="flow-log">
          <li v-for="(row, i) in flowLogs" :key="i">{{ flowText(row) }}</li>
        </ol>
      </section>

      <section class="glass-card detail-section" data-testid="task-approval-actions">
        <h2>审批动作</h2>
        <label class="opinion-label" for="approval-opinion">处理意见</label>
        <textarea id="approval-opinion" v-model="opinion" class="opinion" rows="3" aria-label="处理意见" />
        <p v-if="actionError" class="state error-state" role="alert">{{ actionError }}</p>
        <div class="action-bar">
          <button type="button" class="btn-sm reject" :disabled="submitting" @click="submit('reject')">驳回</button>
          <button type="button" class="btn-sm primary" :disabled="submitting" @click="submit('approve')">审批通过</button>
        </div>
      </section>
    </template>
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

/** P2-02：只处理单条审批任务，数据/动作全部经 approvalTaskService 门面。 */
const route = useRoute()
const router = useRouter()
const taskId = computed(() => String(route.params.id ?? ''))
const opinion = ref('')
const submitting = ref(false)
const actionError = ref('')
const qc = useQueryClient()

const query = useQuery({
  queryKey: computed(() => ['r5', 'approval', 'detail', taskId.value]),
  enabled: computed(() => !!taskId.value),
  queryFn: async () => {
    const response: any = await approvalTaskService.getTaskDetail(taskId.value)
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})

function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}

const basic = computed<Record<string, unknown>>(() => query.data.value ?? {})
const workId = computed(() => String(basic.value.work || basic.value.workId || basic.value.id || taskId.value))
const loadError = computed(() => (query.error.value as Error | null)?.message ?? '')

const formFields = computed<Array<{ key: string; label: string }>>(() => {
  const raw = basic.value.formData ?? basic.value.form ?? basic.value.data
  if (!raw || typeof raw !== 'object') return []
  return Object.entries(raw as Record<string, unknown>)
    .filter(([, value]) => typeof value !== 'object' || value === null)
    .map(([key]) => ({ key, label: key }))
})
const formValues = reactive<Record<string, string>>({})
watch(formFields, (fields) => {
  for (const field of fields) if (!(field.key in formValues)) formValues[field.key] = ''
}, { immediate: true })
const formLoading = computed(() => query.isLoading.value)
const formError = computed(() => loadError.value)

const attachmentsQuery = useQuery({
  queryKey: computed(() => ['r5', 'approval', 'attachments', workId.value]),
  enabled: computed(() => !!workId.value),
  queryFn: () => approvalTaskService.listAttachments(workId.value),
})
const flowQuery = useQuery({
  queryKey: computed(() => ['r5', 'approval', 'flow', workId.value]),
  enabled: computed(() => !!workId.value),
  queryFn: () => approvalTaskService.listFlowLog(workId.value),
})
const attachments = computed(() => asRows(attachmentsQuery.data.value))
const flowLogs = computed(() => asRows(flowQuery.data.value))
function fileName(file: Record<string, unknown>): string {
  return String(file.name || file.fileName || file.title || '附件')
}
function fileUrl(file: Record<string, unknown>): string {
  const raw = String(file.url || file.link || file.downloadUrl || '')
  if (!raw || raw === '#') {
    const id = String(file.id || '')
    return id
      ? '/api/processplatform/assemble/surface/attachment/download/' + encodeURIComponent(id)
      : ''
  }
  try {
    const parsed = new URL(raw, window.location.origin)
    return parsed.origin === window.location.origin ? raw : ''
  } catch {
    return ''
  }
}
function flowText(row: Record<string, unknown>): string {
  return String(row.title || row.activityName || row.person || row.activity || '—')
}

async function submit(action: 'approve' | 'reject'): Promise<void> {
  if (!taskId.value || submitting.value) return
  submitting.value = true
  actionError.value = ''
  const payload = { opinion: opinion.value }
  try {
    if (Object.keys(formValues).length) await approvalTaskService.saveFormData(workId.value, { ...formValues })
    if (action === 'approve') await approvalTaskService.approveTask(taskId.value, payload)
    else await approvalTaskService.rejectTask(taskId.value, payload)
    await qc.invalidateQueries({ queryKey: ['r5', 'approval', 'detail', taskId.value] })
    await qc.invalidateQueries({ queryKey: ['r4', 'approval', 'todo'] })
    await qc.invalidateQueries({ queryKey: ['r14', 'workbench', 'todo'] })
    void router.push('/app/approval/todo')
  } catch (error: any) {
    actionError.value = `提交失败: ${error?.message || ''}`
  } finally {
    submitting.value = false
  }
}

function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r5', 'approval'] })
}
</script>

<style scoped>
.approval-detail { padding: 20px; max-width: 1080px; margin: 0 auto; }
.detail-hero { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 18px 24px; margin-bottom: 16px; }
.detail-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.detail-hero p { margin: 0; opacity: .8; }
.detail-section { padding: 16px 20px; margin-bottom: 14px; }
.detail-section h2 { font-size: 1.05rem; margin: 0 0 12px; }
.detail-section h3 { font-size: .9rem; margin: 14px 0 6px; }
.kv { display: grid; grid-template-columns: 120px 1fr; gap: 6px 12px; margin: 0; }
.kv dt { opacity: .7; }
.kv dd { margin: 0; }
.form-field { display: flex; flex-direction: column; gap: 4px; margin-bottom: 8px; }
.form-field input { padding: 6px 10px; border: 1px solid var(--border, #d1d5db); border-radius: 6px; }
.state { padding: 10px 0; opacity: .75; }
.error-state { color: var(--danger, #ef4444); opacity: 1; }
.detail-list, .flow-log { margin: 0; padding-left: 20px; }
.no-link { opacity: .6; }
.opinion-label { display: block; margin-bottom: 6px; }
.opinion { box-sizing: border-box; width: 100%; padding: 10px; border: 1px solid var(--border, #d1d5db); border-radius: 6px; }
.action-bar { display: flex; justify-content: flex-end; gap: 10px; margin-top: 10px; }
</style>
