<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="approval-detail page-shell" data-testid="approval-task-detail-view">
    <header class="detail-hero o2-card">
      <div>
        <h1>审批任务详情</h1>
        <p>任务 {{ taskId || '—' }} · 基本信息 → 表单/附件 → 流转记录 → 办理</p>
      </div>
      <router-link class="o2-btn o2-btn--ghost" :to="backTarget">返回</router-link>
    </header>

    <p v-if="isCcRead" class="detail-note" role="note" data-testid="cc-read-note">抄送待阅只读视图：按关联工作实例展示审批内容，不提供审批动作。</p>
    <AsyncState
      v-else-if="ccResolveError || loadError || query.isLoading.value"
      :loading="query.isLoading.value"
      :error="ccResolveError || loadError"
      @retry="reload"
    />
    <template v-else>
      <section class="o2-card detail-section" data-testid="task-basic">
        <h2>任务基本信息</h2>
        <p class="data-note" data-testid="task-detail-data-note">数据源不提供应用名称、流程名称、创建时间，相关字段以—显示</p>
        <dl class="kv">
          <dt>任务 ID</dt><dd>{{ taskId }}</dd>
          <dt>标题</dt><dd>{{ displayTaskTitle(basic.title) }}</dd>
          <dt>当前环节</dt><dd>{{ revising ? '补正申请' : assignedApproval ? '审批' : displayActivity(basic.activity) }}</dd>
          <dt>处理人</dt><dd data-testid="task-person">{{ displayPerson(basic.person) }}</dd>
          <dt>任务状态</dt>
          <dd data-testid="task-status">
            <StatusTag
              v-if="basic.task_status"
              :status="String(basic.task_status)"
              :label-map="TASK_STATUS_LABELS"
              :tone-map="TASK_STATUS_TONES"
            />
            <template v-else>—</template>
          </dd>
          <dt>开始时间</dt><dd data-testid="task-start-time">{{ displayDateTime(basic.start_time) }}</dd>
          <dt>截止时间</dt><dd data-testid="task-due-time">{{ displayDateTime(basic.due_time) }}</dd>
          <template v-if="taskCompleted">
            <dt>完成时间</dt><dd data-testid="task-completed-time"><span data-testid="task-end-time">{{ displayDateTime(basic.end_time) }}</span></dd>
          </template>
          <template v-else-if="basic.end_time">
            <dt>结束时间</dt><dd data-testid="task-end-time">{{ displayDateTime(basic.end_time) }}</dd>
          </template>
          <dt>工作编号</dt><dd>{{ basic.work ?? '—' }}</dd>
        </dl>
        <p v-if="displayDateTime(basic.due_time) === '—'" class="detail-note" role="note" data-testid="task-due-note">任务未设置截止时间；完成后显示的是完成时间。</p>
      </section>

      <section class="o2-card detail-section" data-testid="task-form-attachments">
        <h2>表单与附件</h2>
        <AsyncState
          v-if="formLoading || formError"
          :loading="formLoading"
          :error="formError"
          :retryable="false"
        />
        <form v-else-if="formFields.length" @submit.prevent>
          <label v-for="field in formFields" :key="field.key" class="form-field">
            <span>{{ field.label }}</span>
            <input v-model="formValues[field.key]" :aria-label="field.label" :disabled="isCcRead || !actionable || submitting || approvalCommitted" />
          </label>
          <p v-if="!actionable" class="detail-note" role="note" data-testid="task-form-readonly-note">任务不可办理时表单为只读展示。</p>
        </form>
        <p v-else class="state">该任务暂无结构化表单字段，审批动作仍可提交处理意见。</p>
        <h3>附件</h3>
        <p v-if="attachmentsQuery.isError.value" class="state error-state" role="alert">附件加载失败，可重试刷新。</p>
        <EmptyState v-else-if="attachments.length === 0" title="暂无附件" />
        <ul v-else class="detail-list">
          <li v-for="(file, i) in attachments" :key="i">
            <a v-if="fileUrl(file)" :href="fileUrl(file)" :download="fileName(file)">{{ fileName(file) }}</a>
            <span v-else class="no-link">{{ fileName(file) }}（暂无下载链接）</span>
          </li>
        </ul>
      </section>

      <section class="o2-card detail-section" data-testid="task-flow-log">
        <h2>流转记录</h2>
        <ListLoadError v-if="flowLoadError" mode="empty" :message="flowLoadError" @retry="() => void flowQuery.refetch()" />
        <EmptyState v-else-if="flowLogs.length === 0" title="暂无流转记录" />
        <ol v-else class="flow-log">
          <li v-for="(row, i) in flowLogs" :key="i" class="flow-row" data-testid="flow-log-row" :title="flowText(row)">
            <span class="flow-index">{{ i + 1 }}.</span>
            <span class="flow-action">{{ flowAction(row) }}</span>
            <span class="flow-person">办理人：{{ displayPerson(row.person) }}</span>
            <span class="flow-time">
              <time v-if="row.createTime" :datetime="String(row.createTime)">{{ flowTime(row) }}</time>
              <template v-else>时间未知</template>
            </span>
            <span v-if="flowContent(row)" class="flow-content">意见：{{ flowContent(row) }}</span>
          </li>
        </ol>
      </section>

      <section class="o2-card detail-section" data-testid="task-approval-actions">
        <h2>{{ revising ? '补正申请' : '审批动作' }}</h2>
        <p v-if="revising" class="detail-note">请根据流转记录中的退回原因修改表单，提交后将送回原审批人。</p>
        <p v-else-if="assignedApproval && actionable" class="detail-note">材料不全可退回发起人补正。驳回将结束本次申请。</p>
        <label class="opinion-label" for="approval-opinion">处理意见</label>
        <textarea id="approval-opinion" v-model="opinion" class="opinion" rows="3" aria-label="处理意见" />
        <AsyncState v-if="actionError" :error="actionError" :retryable="false" />
        <!-- t122 H1：审批已提交、保存失败时单独成域，只给「重试保存表单」。 -->
        <div v-if="saveError" class="state error-state" role="alert" data-testid="approval-save-error">
          <span>{{ saveError }}</span>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="submitting" @click="retrySaveForm">
            重试保存表单
          </button>
        </div>
        <p v-if="!actionable" class="state blocked-note" data-testid="approval-blocked-reason" role="status">{{ blockReason }}</p>
        <div v-if="!isCcRead" class="action-bar">
          <button v-if="!revising" type="button" class="o2-btn o2-btn--danger" :disabled="submitting || !actionable || approvalCommitted" @click="submit('reject')">驳回</button>
          <button type="button" class="o2-btn o2-btn--primary" :disabled="submitting || !actionable || approvalCommitted" @click="submit('approve')">{{ revising ? '补正并重新提交' : '审批通过' }}</button>
        </div>
        <!-- t441（选项 C）：指派/转办。可见性按角色（当前办理人 / 发起人 / admin），
             目标人从人员目录选，二次确认后才发请求。 -->
        <div v-if="canAssign && !revising && !isCcRead" class="transfer-row">
          <p class="transfer-current" data-testid="transfer-current-person">
            当前处理人：{{ currentPersonName || currentPersonId || '—' }}
          </p>
          <button type="button" class="o2-btn o2-btn--ghost" :disabled="submitting || approvalCommitted" @click="transferOpen = !transferOpen">指派/转办</button>
          <div v-if="transferOpen" class="transfer-panel" data-testid="task-transfer">
            <label class="opinion-label" for="transfer-person">指派/转办给（从人员目录选择）</label>
            <OrganizationSelector
              id="transfer-person"
              v-model="transferSelected"
              mode="single"
              :types="['person']"
              :searcher="searchAssignPersons"
              :disabled="submitting || approvalCommitted"
              placeholder="搜索姓名后选择目标人员"
            />
            <button
              type="button"
              class="o2-btn o2-btn--primary"
              :disabled="submitting || approvalCommitted || !transferPerson.trim()"
              @click="askTransfer"
            >
              提交指派
            </button>
            <p v-if="transferNotice" class="state success-state" role="status">{{ transferNotice }}</p>
          </div>
        </div>
        <ConfirmDialog
          :open="transferConfirmOpen"
          title="确认指派/转办"
          :message="transferConfirmMessage"
          confirm-text="确认指派"
          :busy="submitting"
          @confirm="submitTransfer"
          @cancel="transferConfirmOpen = false"
        />
        <!-- t474：退回（回到上一节点重新审批，原意见保留）。只在可办理态显示。 -->
        <div v-if="actionable && !revising && !isCcRead" class="rollback-row" data-testid="task-rollback">
          <button type="button" class="o2-btn o2-btn--ghost" :disabled="submitting || approvalCommitted" @click="rollbackOpen = !rollbackOpen">退回</button>
          <div v-if="rollbackOpen" class="rollback-panel">
            <label class="opinion-label" for="rollback-reason">退回原因（必填）</label>
            <textarea id="rollback-reason" v-model="rollbackReason" rows="2" aria-label="退回原因" />
            <button
              type="button"
              class="o2-btn o2-btn--danger"
              :disabled="submitting || approvalCommitted || !rollbackReason.trim()"
              @click="askRollback"
            >
              提交退回
            </button>
            <p v-if="rollbackNotice" class="state success-state" role="status">{{ rollbackNotice }}</p>
          </div>
        </div>
        <ConfirmDialog
          :open="rollbackConfirmOpen"
          title="确认退回"
          :message="rollbackConfirmMessage"
          confirm-text="确认退回"
          tone="warning"
          :busy="submitting"
          @confirm="submitRollback"
          @cancel="rollbackConfirmOpen = false"
        />
      </section>
    </template>
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService, orgPersonService, processStartService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, reactive, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSession } from '@oa4rust/sdk/vue'
import { AsyncState, ConfirmDialog, EmptyState, OrganizationSelector, StatusTag, type OrganizationSelectorItem } from '@oa4rust/ui'
import { formatBusinessDateTime } from '../utils/date'
import { formFieldLabel } from '../utils/formFieldLabels'
import { displayTodoTitle, isRawProcessKey } from '../utils/processTitle'
import { TASK_STATUS_LABELS, TASK_STATUS_TONES, isTaskStatusActionable, taskStatusBlockReason } from '../utils/taskStatus'
import { describeFailure, requireSuccess } from './envelopeGuard'
// biome-ignore lint/correctness/noUnusedImports: Vue 模板消费组件导入。
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'

/** P2-02：只处理单条审批任务，数据/动作全部经 approvalTaskService 门面。 */
const route = useRoute()
const router = useRouter()
/** issue-645：抄送待阅详情以 x_work.id 进入，先解析该工作实例真实任务 ID，禁止把工作/阅读 ID 当 taskId 查询。 */
const isCcRead = computed(() => String(route.query?.source ?? '') === 'cc-read')
const resolvedCcTaskId = ref('')
const ccResolveError = ref('')
const taskId = computed(() => (isCcRead.value ? resolvedCcTaskId.value : String(route.params.id ?? '')))
watch(
  [isCcRead, () => String(route.params.id ?? '')],
  async ([readMode, paramId]) => {
    resolvedCcTaskId.value = ''
    ccResolveError.value = ''
    if (!readMode || !paramId) return
    try {
      const task = await approvalTaskService.listTaskByWork(paramId)
      const id = typeof task === 'string' ? task : String((task as { id?: unknown } | null | undefined)?.id ?? '')
      if (!id) ccResolveError.value = '未找到该抄送记录关联的审批任务'
      else resolvedCcTaskId.value = id
    } catch (error) {
      ccResolveError.value = error instanceof Error ? error.message : '关联审批任务解析失败'
    }
  },
  { immediate: true },
)
/**
 * 「返回」与提交后的落点：有来源页就回来源页，深链直达才回待办。
 *
 * 详情可以从待办、抄送、工作台多处进入；写死 /approval/todo 会让从抄送页
 * 进来的人办完/看完被丢进一个不包含该条目的列表（可用性排查 ⑤ 返回状态）。
 */
const backTarget = computed(() => {
  // 可选链：部分测试替身只实现了 push，没有 options/history（真实 vue-router 必有）。
  const back = router.options?.history?.state?.back
  return typeof back === 'string' && back.startsWith('/') ? back : '/approval/todo'
})
const opinion = ref('')
const submitting = ref(false)
const actionError = ref('')
/**
 * t122 H1：审批与保存是两个错误域。
 * approving → saving → success / saveFailed；审批一旦成功（saving 起）就不可再次审批，
 * 保存失败只允许「重试保存表单」，避免重复 POST complete。
 */
const approvalPhase = ref<'idle' | 'approving' | 'saving' | 'saveFailed' | 'success'>('idle')
const approvalCommitted = computed(() => !['idle', 'approving'].includes(approvalPhase.value))
const saveError = ref('')
const qc = useQueryClient()

const query = useQuery({
  queryKey: computed(() => ['r5', 'approval', 'detail', taskId.value]),
  enabled: computed(() => !!taskId.value && !ccResolveError.value),
  queryFn: async () => {
    const response: any = requireSuccess(await approvalTaskService.getTaskDetail(taskId.value))
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})

function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}

const basic = computed<Record<string, unknown>>(() => query.data.value ?? {})
const revising = computed(() => basic.value.activity_token === 'oa-revise')
const assignedApproval = computed(() => basic.value.activity_token === 'oa-approval')
const workId = computed(() => String(basic.value.work || basic.value.workId || basic.value.id || taskId.value))
const loadError = computed(() => (query.error.value as Error | null)?.message ?? '')
const actionable = computed(() => isTaskStatusActionable(basic.value.task_status))
const blockReason = computed(() => (actionable.value ? '' : taskStatusBlockReason(basic.value.task_status)))
/** 已完成任务的 end_time 是完成时间：追加「完成时间」行，原「截止时间」行按契约保留。 */
const taskCompleted = computed(() => String(basic.value.task_status ?? '').trim().toLowerCase() === 'completed')

/** 处理人空值（含空串）统一占位，不留空行。 */
function displayPerson(person: unknown): string {
  return String(person ?? '').trim() || '—'
}

/** 服务端时间可能带秒/微秒：业务时间统一截到分（YYYY-MM-DD HH:mm），空值占位。 */
function displayDateTime(value: unknown): string {
  const text = String(value ?? '').trim()
  return text ? formatBusinessDateTime(text) : '—'
}

/** 活动 token → 可读名：已知 token 中文化，未登记的 token 原样保留，别把真实活动名吞掉。 */
const ACTIVITY_LABELS: Record<string, string> = { start: '起始环节', end: '结束环节' }
function displayActivity(activity: unknown): string {
  const raw = String(activity ?? '').trim()
  if (!raw) return '—'
  return ACTIVITY_LABELS[raw.toLowerCase()] ?? raw
}

/** 后端把内部标记拼进标题（u2.rs 的 format!("start:{title}")）：先剥 start: 前缀，剩原始键才走通用兜底。 */
function displayTaskTitle(title: unknown): string {
  const raw = String(title ?? '').trim()
  if (!raw) return '新审批'
  const stripped = raw.replace(/^start:/i, '').trim()
  if (!stripped) return '新审批'
  if (!isRawProcessKey(stripped)) return stripped
  return displayTodoTitle(stripped, undefined, '新审批')
}

/** 表单值 → 可编辑文本：布尔/数字走 String()；null/undefined 视为无值（不把字面量 "null" 回写）；对象/数组不进入表单。 */
function formValueText(value: unknown): string {
  if (value === null || value === undefined) return ''
  if (typeof value === 'object') return ''
  return String(value)
}
const formFields = computed<Array<{ key: string; label: string; value: string }>>(() => {
  const raw = basic.value.formData ?? basic.value.form ?? basic.value.data
  if (!raw || typeof raw !== 'object') return []
  return Object.entries(raw as Record<string, unknown>)
    .filter(([, value]) => typeof value !== 'object' || value === null)
    .map(([key, value]) => ({ key, label: formFieldLabel(key), value: formValueText(value) }))
})
const formValues = reactive<Record<string, string>>({})
/** 加载时的字段值基线：提交时只回写与基线不同的键，避免把未改动的值再写一遍。 */
const formBaseline = reactive<Record<string, string>>({})
watch(taskId, () => {
  for (const key of Object.keys(formValues)) delete formValues[key]
  for (const key of Object.keys(formBaseline)) delete formBaseline[key]
  opinion.value = ''
  approvalPhase.value = 'idle'
  actionError.value = ''
  saveError.value = ''
  rollbackReason.value = ''
  rollbackOpen.value = false
  transferSelected.value = []
})
watch(formFields, (fields) => {
  for (const field of fields) {
    if (!(field.key in formValues)) formValues[field.key] = field.value
    if (!(field.key in formBaseline)) formBaseline[field.key] = field.value
  }
}, { immediate: true })
/** 用户真正改过的键：与加载基线不同才算脏，未改动返回空对象。 */
function dirtyFormValues(): Record<string, string> {
  const changed: Record<string, string> = {}
  for (const [key, value] of Object.entries(formValues)) if (value !== formBaseline[key]) changed[key] = value
  return changed
}
const formLoading = computed(() => query.isLoading.value)
const formError = computed(() => loadError.value)

const attachmentsQuery = useQuery({
  queryKey: computed(() => ['r5', 'approval', 'attachments', workId.value]),
  enabled: computed(() => !!workId.value),
  queryFn: async () => requireSuccess(await approvalTaskService.listAttachments(workId.value)),
})
const flowQuery = useQuery({
  queryKey: computed(() => ['r5', 'approval', 'flow', workId.value]),
  enabled: computed(() => !!workId.value),
  queryFn: async () => requireSuccess(await approvalTaskService.listFlowLog(workId.value)),
})
const attachments = computed(() => asRows(attachmentsQuery.data.value))
const flowLogs = computed(() => asRows(flowQuery.data.value))
const flowLoadError = computed(() => (flowQuery.error.value ? describeListError('流转记录加载失败', flowQuery.error.value) : ''))
function fileName(file: Record<string, unknown>): string {
  return String(file.name || file.fileName || file.title || '附件')
}
function fileUrl(file: Record<string, unknown>): string {
  const raw = String(file.url || file.link || file.downloadUrl || '')
  if (!raw || raw === '#') {
    const id = String(file.id || '')
    return id
      ? '/processplatform/assemble/surface/attachment/download/' + encodeURIComponent(id)
      : ''
  }
  try {
    const parsed = new URL(raw, window.location.origin)
    return parsed.origin === window.location.origin ? raw : ''
  } catch {
    return ''
  }
}
/** 流转行摘要（悬浮提示）：动作（缺省环节名，再缺省标题）· 办理人；空值占位。 */
function flowText(row: Record<string, unknown>): string {
  const head = String(row.action || row.activityName || row.title || row.activity || '').trim()
  const who = String(row.person || '').trim()
  return [head, who].filter(Boolean).join(' · ') || '—'
}
/** 流转行动作：后端 action 已中文化；缺省用环节名，两者皆空才回落标题。 */
function flowAction(row: Record<string, unknown>): string {
  const action = String(row.action ?? '').trim()
  if (action) return action
  const activity = String(row.activityName || row.activity || '').trim()
  if (activity) return displayActivity(activity)
  const title = String(row.title ?? '').trim()
  return title ? displayTaskTitle(title) : '动作未知'
}
/** 流转行时间：服务端时间截到分钟；缺值如实说未知，不伪造时间。 */
function flowTime(row: Record<string, unknown>): string {
  const raw = String(row.createTime ?? '').trim()
  return raw ? formatBusinessDateTime(raw) : '时间未知'
}
/** 流转行意见：后端 content 原文；空值返回空串，模板据此整段隐藏。 */
function flowContent(row: Record<string, unknown>): string {
  return String(row.content ?? '').trim()
}

async function submit(action: 'approve' | 'reject'): Promise<void> {
  if (!taskId.value || submitting.value || approvalCommitted.value) return
  if (!actionable.value) {
    actionError.value = blockReason.value
    return
  }
  submitting.value = true
  actionError.value = ''
  saveError.value = ''
  approvalPhase.value = 'approving'
  const changed = dirtyFormValues()
  const payload = { opinion: opinion.value, ...(Object.keys(changed).length ? { formPatch: changed } : {}) }
  try {
    const result = requireSuccess(action === 'approve'
      ? await approvalTaskService.approveTask(taskId.value, payload)
      : await approvalTaskService.rejectTask(taskId.value, payload)) as { data?: { formSaved?: boolean } }
    if (result?.data?.formSaved) Object.assign(formBaseline, changed)
    approvalPhase.value = 'saving'
    await finishApproval()
  } catch (error: any) {
    if (approvalPhase.value === 'saving') {
      approvalPhase.value = 'saveFailed'
      saveError.value = describeFailure('审批已完成，但表单数据保存失败', error)
    } else {
      approvalPhase.value = 'idle'
      actionError.value = describeFailure('提交失败', error)
    }
  } finally {
    submitting.value = false
  }
}

/** 审批已成功后的收尾：回写表单、刷新缓存、回到来源页。保存失败向上抛，由调用方落 saveFailed。 */
async function finishApproval(): Promise<void> {
  await saveChangedFormValues()
  approvalPhase.value = 'success'
  saveError.value = ''
  try {
    await qc.invalidateQueries({ queryKey: ['r5', 'approval', 'detail', taskId.value] })
    await qc.invalidateQueries({ queryKey: ['r4', 'approval', 'todo'] })
    await qc.invalidateQueries({ queryKey: ['r16', 'approval', 'done'] })
    await qc.invalidateQueries({ queryKey: ['r9', 'approval', 'started'] })
    await qc.invalidateQueries({ queryKey: ['r5', 'approval', 'flow', workId.value] })
    await qc.invalidateQueries({ queryKey: ['r14', 'workbench', 'todo'] })
    void router.push(backTarget.value)
  } catch {
    // 审批与表单已落库；刷新/跳转失败不改变已提交事实，用户可手动返回。
  }
}

/** 只重试保存：绝不再次提交审批。 */
async function retrySaveForm(): Promise<void> {
  if (approvalPhase.value !== 'saveFailed' || submitting.value) return
  submitting.value = true
  saveError.value = ''
  approvalPhase.value = 'saving'
  try {
    await finishApproval()
  } catch (error: any) {
    approvalPhase.value = 'saveFailed'
    saveError.value = describeFailure('审批已完成，但表单数据保存失败', error)
  } finally {
    submitting.value = false
  }
}

/**
 * t418：转办给指定人员。后端真实端点 POST /task/{id}/transfer/{person}
 * （会话门 + 归属门 + 状态守卫 active/pending/processing + x_record transfer）；
 * 失败时把服务端 message 原文回显，不吞成通用文案。
 */
// t441（选项 C）：指派/转办的可见性与目标人选择。
// 后端授权面 = 当前办理人 ∪ 发起人 ∪ 上游办理人 ∪ admin（见 task_transfer）；
// 前端只据此决定可见性，真正的判定在服务端。
const session = useSession()
const me = computed(() => String(session.state.user?.unique ?? session.state.user?.id ?? ''))
const isAdminRole = computed(() =>
  (session.state.user?.roles ?? []).some((r: unknown) => String(r).toLowerCase() === 'admin'),
)
const initiator = computed(() => String(basic.value.creator ?? basic.value.creatorPerson ?? ''))
const canAssign = computed(
  () => actionable.value || isAdminRole.value || (me.value !== '' && initiator.value === me.value),
)
const currentPersonId = computed(() => String(basic.value.person ?? ''))
const currentPersonName = ref('')
const transferSelected = ref<OrganizationSelectorItem[]>([])
const transferOpen = ref(false)
const transferConfirmOpen = ref(false)
const transferNotice = ref('')
const transferPerson = computed(() => String(transferSelected.value[0]?.id ?? ''))
const transferConfirmMessage = computed(
  () =>
    `将把「${String(basic.value.title ?? taskId.value)}」指派/转办给 ` +
    `${String(transferSelected.value[0]?.name ?? '')}（${transferPerson.value}）。` +
    '这会改变当前处理人。',
)
// 当前处理人姓名：复用组织人员详情端点（id → name），失败时退回显示 id。
watch([currentPersonId, transferOpen], async () => {
  const id = currentPersonId.value
  if (!id || !transferOpen.value) return
  try {
    const response: any = requireSuccess(await orgPersonService.getPersonDetail(id))
    const row = (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
    currentPersonName.value = String(row.name ?? '')
  } catch {
    currentPersonName.value = ''
  }
})
/** 目标人候选：真实人员目录搜索；过滤自己与当前处理人。 */
async function searchAssignPersons(
  _type: string,
  keyword: string,
): Promise<OrganizationSelectorItem[]> {
  const response: any = requireSuccess(
    assignedApproval.value ? await processStartService.approvers(keyword.trim())
      : await orgPersonService.searchPeople({ name: keyword.trim() }, 1, 20),
  )
  const list = response?.data?.data ?? response?.data ?? []
  const rows = Array.isArray(list) ? (list as Record<string, unknown>[]) : []
  return rows.flatMap((row) => {
    const id = String(row.id ?? row.unique ?? '')
    if (!id || id === currentPersonId.value || (me.value !== '' && id === me.value)) return []
    return [{ id, name: String(row.name ?? row.userName ?? '未命名人员'), type: 'person' as const }]
  })
}
function askTransfer(): void {
  if (submitting.value || approvalCommitted.value || !transferPerson.value) return
  transferConfirmOpen.value = true
}
async function submitTransfer(): Promise<void> {
  const person = transferPerson.value
  transferConfirmOpen.value = false
  if (!taskId.value || submitting.value || approvalCommitted.value || !person) return
  submitting.value = true
  actionError.value = ''
  transferNotice.value = ''
  try {
    const response: any = requireSuccess(
      await approvalTaskService.transferTask(taskId.value, person),
    )
    const payload = (response?.data ?? response ?? {}) as Record<string, unknown>
    const to = String(payload.toPerson ?? payload.person ?? person)
    transferSelected.value = []
    transferNotice.value = `已指派/转办给 ${to}`
    await qc.invalidateQueries({ queryKey: ['r5', 'approval', 'detail', taskId.value] })
    await qc.invalidateQueries({ queryKey: ['r4', 'approval', 'todo'] })
    await qc.invalidateQueries({ queryKey: ['r14', 'workbench', 'todo'] })
  } catch (error: any) {
    actionError.value = describeFailure('转办失败', error)
  } finally {
    submitting.value = false
  }
}

// t474：退回（回到上一节点重新审批）。后端 PUT /work/v2/{id}/rollback 有状态机守卫
// 与归属门；前端要求必填原因、二次确认、busy 防重，失败回显服务端原文。
const rollbackOpen = ref(false)
const rollbackReason = ref('')
const rollbackConfirmOpen = ref(false)
const rollbackNotice = ref('')
const rollbackConfirmMessage = computed(
  () =>
    `将把「${String(basic.value.title ?? taskId.value)}」退回${assignedApproval.value ? '发起人补正' : '到上一节点重新审批'}。` +
    `原因：${rollbackReason.value.trim()}。原审批意见会保留。`,
)
function askRollback(): void {
  if (submitting.value || approvalCommitted.value || !rollbackReason.value.trim()) return
  rollbackConfirmOpen.value = true
}
async function submitRollback(): Promise<void> {
  const reason = rollbackReason.value.trim()
  rollbackConfirmOpen.value = false
  if (!workId.value || submitting.value || approvalCommitted.value || !reason) return
  submitting.value = true
  actionError.value = ''
  rollbackNotice.value = ''
  try {
    requireSuccess(await approvalTaskService.rollbackTask(workId.value, reason))
    rollbackReason.value = ''
    rollbackOpen.value = false
    rollbackNotice.value = assignedApproval.value ? '已退回发起人补正' : '已退回上一节点'
    await qc.invalidateQueries({ queryKey: ['r16', 'approval', 'done'] })
    await qc.invalidateQueries({ queryKey: ['r5', 'approval', 'flow', workId.value] })
    await qc.invalidateQueries({ queryKey: ['r5', 'approval', 'detail', taskId.value] })
    await qc.invalidateQueries({ queryKey: ['r4', 'approval', 'todo'] })
    await qc.invalidateQueries({ queryKey: ['r14', 'workbench', 'todo'] })
    void router.push(backTarget.value)
  } catch (error: any) {
    actionError.value = describeFailure('退回失败', error)
  } finally {
    submitting.value = false
  }
}

/** 只回写脏字段：直接构造 changed 载荷，不改动界面上的 formValues；保存成功后同步基线。 */
async function saveChangedFormValues(): Promise<void> {
  const changed = dirtyFormValues()
  if (!Object.keys(changed).length) return
  requireSuccess(await approvalTaskService.saveFormData(workId.value, changed))
  Object.assign(formBaseline, changed)
}

function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r5', 'approval'] })
}
</script>

<style scoped>
/* 布局胶水：共享类由 o2-design.css 单一来源定义，本页只约束宽度与纵向节奏。 */
.approval-detail { display: flex; flex-direction: column; gap: var(--space-4); max-width: 1180px; }
.opinion { box-sizing: border-box; width: 100%; min-height: 84px; padding: var(--space-2) var(--space-3); border: 1px solid var(--hairline); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink); font: inherit; font-size: var(--font-size-sm); resize: vertical; }
.opinion:focus-visible { border-color: var(--brand); outline: 2px solid var(--brand-soft); outline-offset: 1px; }
/* 不可办理状态的原因提示：与错误态区分，用告警色。 */
.blocked-note { color: var(--color-warning); }
/* 流转行：四要素在同一行内可换行；意见独占一行以便长文本阅读。 */
.flow-row { display: flex; flex-wrap: wrap; align-items: baseline; gap: 2px 10px; }
.flow-index { color: var(--ink-muted); font-variant-numeric: tabular-nums; }
.flow-content { flex-basis: 100%; color: var(--ink-secondary); }
.detail-note { margin: var(--space-2) 0 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
</style>
