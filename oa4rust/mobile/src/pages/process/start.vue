<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onLoad } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { draftApi, fileApi, processApi } from '@/services'
import { readableProcessName } from '@/services/processDisplayName'
import { useSession } from '@/store/session'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { feedback, onceAction } from '@/ux/actionFeedback'
import { formatDateTime } from '@/utils/datetime'
import {
  computeGroupOrder,
  initialValues,
  type MobileFormField,
  type MobileFormGroup,
  parseMobileForm,
  validateSimpleForm,
} from '@/utils/form'
import { createLatestGate } from '@/utils/latest'
import { describeLoadError, loadList } from '@/utils/loadList'
import { clearPendingWork, readPendingWork, readPendingWorks, savePendingWork } from './pendingWork'
import { clearStartIdempotencyKey, getOrCreateStartIdempotencyKey } from './startIdempotency'

const session = useSession()

const processes = ref<Array<{ id: string; name: string; createTime: string }>>([])
const loading = ref(false)
const submitTip = ref('')
const processError = ref('')

const showForm = ref(false)
const formLoading = ref(false)
const formError = ref('')
const selectedProcessId = ref('')
const selectedProcessName = ref('')
const title = ref('')
const fields = ref<MobileFormField[]>([])
const groups = ref<MobileFormGroup[]>([])
const values = ref<Record<string, string>>({})
const errors = ref<Record<string, string>>({})
const submitting = ref(false)
// 部分失败保护：startWork 已建单、saveWorkData 失败时保留工作 ID。
// 重试只重试保存，绝不会因为用户再点一次「发起」而建出第二个工作实例。
const createdWorkId = ref('')
const draftNotice = ref(''), draftError = ref('')
const formGate = createLatestGate()
// issue-685：附件上传独立序号，切换流程令旧上传结果失效。
const attachmentGate = createLatestGate()
// issue-682：表单定义加载状态显式区分「未加载/加载中/失败/无表单/已就绪」。
const formResolved = ref(false)
// issue-677：通用申请审批人选择。
const approvers = ref<Array<{ id: string; name: string }>>([])
const approverId = ref('')
const isGeneralApproval = computed(() => selectedProcessId.value === 'oa-general-approval')

// 附件（FILE_FILE）：fieldKey → 已上传附件 {id,name}[]
const attachments = ref<Record<string, Array<{ id: string; name: string }>>>({})
const uploadingKey = ref('')

/**
 * 进入页面时复用最近一条「已建单、未保存表单」的续作记录（t27/t34）：
 * createdWorkId 只活在内存里，离开页面再回来就会丢，重试会重复建单。
 * t34 起记录按流程分槽：这里恢复最近一条，其余的在切换到对应流程时恢复。
 */
function restorePendingWork(): void {
  const pendingWorks = readPendingWorks(uni)
  const pending = pendingWorks[0]
  if (!pending) return
  selectedProcessId.value = pending.processId
  selectedProcessName.value = pending.processName
  title.value = pending.title
  createdWorkId.value = pending.workId
  const others = pendingWorks.length - 1
  submitTip.value =
    `上次发起已创建流程（${pending.workId}），但表单数据未保存成功：再次点击「发起」只重试保存，不会重复建单。` +
    (others > 0 ? ` 另有 ${others} 个流程有未完成的发起记录，切换到对应流程时会自动恢复。` : '')
}

/** 放弃续作记录：传 processId 只清该流程（成功 / 失效），不传清空。 */
function dropPendingWork(processId?: string): void {
  clearPendingWork(uni, processId)
}

onLoad(async (options?: Record<string, unknown>) => {
  if (!(await ensureAuthenticated())) { uni.navigateBack(); return }
  const raw = options?.draft
  const draftId = String(Array.isArray(raw) ? raw[0] : (raw ?? '')).trim()
  // 草稿有自己的续作路径：草稿场景不恢复半成品记录，避免把 A 流程的实例套到 B 流程上。
  if (!draftId) restorePendingWork()
  await loadProcesses()
  if (draftId) void loadDraft(draftId, { loading, processError, processes, title, values, fields, attachments, selectedProcessId, selectedProcessName, draftNotice, draftError, loadBoundForm })
  else {
    reconcilePendingProcess()
    if (selectedProcessId.value) void loadBoundForm(selectedProcessId.value)
  }
})

async function loadProcesses() {
  loading.value = true
  submitTip.value = ''
  const outcome = await loadList(() => processApi.startableProcesses(), {
    previousRows: processes.value,
    label: '可发起流程加载失败',
    map: (payload) => {
      const rows: unknown[] = Array.isArray(payload) ? payload : ((payload as { data?: unknown[] })?.data ?? [])
      return (rows as Array<Record<string, unknown>>)
        .map((row) => ({
          id: String(row.id ?? ''),
          name: readableProcessName(row.name),
          // 服务端时间带微秒（2026-11-20 17:26:42.776359），统一格式化为分钟精度（R522）。
          createTime: formatDateTime(String(row.createTime ?? '')),
        }))
        .filter((p) => p.id)
    },
  })
  processes.value = outcome.rows
  processError.value = outcome.ok ? '' : outcome.error
  loading.value = false
}

function pickProcess(p: { id: string; name: string }): void {
  if (p.id === selectedProcessId.value) return
  // 提交在途时切换会让落盘/清槽指向错的流程（t50 F1）：函数级守卫（按钮同时置灰）。
  if (submitting.value) {
    feedback.error('正在提交，请稍候再切换流程')
    return
  }
  attachmentGate.begin()
  selectedProcessId.value = p.id
  selectedProcessName.value = p.name
  values.value = {}
  errors.value = {}
  fields.value = []
  groups.value = []
  attachments.value = {}
  if (typeof uploadingKey !== 'undefined') uploadingKey.value = ''
  formResolved.value = false
  approverId.value = ''
  // 每个流程有自己的续作槽：切回来时恢复该流程的实例与标题，别的流程的记录不动。
  const pending = readPendingWork(uni, p.id)
  createdWorkId.value = pending?.workId ?? ''
  title.value = pending?.title ?? ''
  submitTip.value = pending
    ? `该流程上次已创建实例（${pending.workId}），再次点击「发起」只重试保存表单。`
    : ''
  if (isGeneralApproval.value) void loadApprovers()
  void loadBoundForm(p.id)
}

/** 把续作记录里的表单值/附件引用叠加到刚加载的表单上（t37）。 */
// 只填表单真实声明过的字段：陈旧键不能进入 saveWorkData 的 payload。
// 没有可恢复内容时必须显式提示重填，不能静默以空白数据保存。
function applyPendingForm(): void {
  const pending = readPendingWork(uni, selectedProcessId.value)
  if (!pending) return
  if (pending.values) {
    for (const field of fields.value) {
      const value = pending.values[field.key]
      if (typeof value === 'string') values.value[field.key] = value
    }
  }
  if (pending.attachments) {
    for (const field of fields.value) {
      const list = pending.attachments[field.key]
      if (!Array.isArray(list) || list.length === 0) continue
      attachments.value[field.key] = list.map((a) => ({ id: a.id, name: a.name || '附件' }))
    }
  }
  submitTip.value = pending.values
    ? `已恢复上次创建的实例（${pending.workId}）与已填写的表单内容，请核对后再次提交。`
    : `已恢复上次创建的实例（${pending.workId}），但表单内容未能保存，请重新填写后再提交。`
}

/**
 * 续作指向的流程已不可发起时（t37）：给出可操作提示并让用户另选流程。
 * 列表加载失败时不判定（可能只是网络问题），保留记录等下次进入。
 */
function reconcilePendingProcess(): void {
  const processId = selectedProcessId.value
  if (!processId || processError.value) return
  if (processes.value.some((p) => p.id === processId)) return
  createdWorkId.value = ''
  title.value = ''
  selectedProcessId.value = ''
  selectedProcessName.value = ''
  dropPendingWork(processId)
  submitTip.value = '上次未完成的流程已不可发起，已清除该续作记录，请重新选择流程发起。'
}

async function loadApprovers(): Promise<void> {
  try {
    const payload = await processApi.approvers()
    const rows: unknown[] = Array.isArray(payload) ? (payload as unknown[]) : ((payload as { data?: unknown[] })?.data ?? [])
    approvers.value = (rows as Array<Record<string, unknown>>)
      .map((r) => ({ id: String(r.id ?? ''), name: String(r.name ?? r.id ?? '') }))
      .filter((a) => a.id)
  } catch {
    approvers.value = []
  }
}
function onApproverChange(e: { detail: { value: number } }): void {
  approverId.value = approvers.value[Number(e.detail.value)]?.id ?? ''
}

async function loadBoundForm(processId: string): Promise<void> {
  const token = formGate.begin()
  formLoading.value = true
  formError.value = ''
  formResolved.value = false
  try {
    const detail = await processApi.getProcess(processId)
    if (!formGate.isLatest(token)) return
    const definition = (detail.data?.processDefinition ?? detail.data) as Record<string, unknown> | undefined
    const begin = definition?.begin as Record<string, unknown> | undefined
    const manualList = definition?.manualList as Array<Record<string, unknown>> | undefined
    const formFlag =
      (typeof begin?.form === 'string' && begin.form) ||
      (typeof manualList?.[0]?.form === 'string' && manualList[0].form) ||
      ''
    if (!formFlag) {
      fields.value = []
      groups.value = []
      showForm.value = false
      if (formGate.isLatest(token)) formResolved.value = true
      return
    }
    const formResp: { data?: unknown } = await processApi.getForm(formFlag)
    if (!formGate.isLatest(token)) return
    const form = parseMobileForm(formResp.data)
    fields.value = form.fields
    groups.value = form.groups
    values.value = initialValues(form.fields)
    // 表单结构就绪后再叠加续作记录里的值与附件（只填表单声明过的字段）。
    applyPendingForm()
    showForm.value = form.fields.length > 0
    formResolved.value = true
  } catch (e) {
    // 失败保留旧表单字段并显式报错，不能和「这个流程真的没有表单」混成同一种空态。
    if (!formGate.isLatest(token)) return
    formError.value = describeLoadError('表单加载失败', e)
  } finally {
    if (formGate.isLatest(token)) formLoading.value = false
  }
}

/** 按 groupLabel 分组渲染（默认组 groupLabel='' 归到无标题分区）。 */
const groupOrder = computed(() => computeGroupOrder(fields.value, groups.value))
function fieldsInGroup(label: string): MobileFormField[] {
  if (label === '') return fields.value.filter((f) => f.groupId === '')
  return fields.value.filter((f) => (f.groupLabel || f.groupId) === label || (label && f.groupId === label))
}
function groupTitle(label: string): string {
  if (label === '') return ''
  return groups.value.find((g) => (g.label || g.id) === label)?.label || ''
}

async function submit(): Promise<void> {
  if (submitting.value) return
  if (!onceAction('process-start-submit')) return
  if (!selectedProcessId.value || !title.value.trim()) {
    submitTip.value = '请选择流程并填写标题'
    return
  }
  // issue-682：表单定义加载中或失败时绝不允许建单，避免服务端用空对象初始化表单。
  if (!formResolved.value || formLoading.value || formError.value) {
    submitTip.value = formError.value ? '表单加载失败，请重试后再发起' : '表单尚未加载完成，请稍候再发起'
    return
  }
  // issue-677：通用申请必须选择审批人。
  if (isGeneralApproval.value && !approverId.value) {
    submitTip.value = '请选择审批人'
    return
  }
  // issue-683：附件上传未完成时不得发起，避免后到的文件漏出已提交表单。
  if (uploadingKey.value) {
    submitTip.value = '请等待附件上传完成后再发起'
    return
  }
  if (fields.value.length) {
    errors.value = validateSimpleForm(fields.value, values.value, attachments.value)
    if (Object.keys(errors.value).length) {
      submitTip.value = '请先修正表单校验错误'
      return
    }
  }
  submitTip.value = ''
  submitting.value = true
  // 提交在途期间用户仍可能切流程 / 改表单：落盘与清槽必须用本次快照，
  // 不能用「当前选中」，否则会丢掉自己的实例或误删别的流程的续作（t50 F1）。
  const processId = selectedProcessId.value
  const processName = selectedProcessName.value
  const workTitle = title.value.trim()
  const valuesSnapshot = { ...values.value }
  const attachmentsSnapshot = { ...attachments.value }
  // 已建单（上一次保存表单失败）时跳过建单，直接重试保存，避免重复审批单。
  let workId = createdWorkId.value
  try {
    if (!workId) {
      // t31：建单前取稳定幂等键；建单响应丢失时重试复用同键，服务端按 (creator,key) 去重只建一单。
      const idempotencyKey = getOrCreateStartIdempotencyKey(uni, processId)
      const created = await processApi.startWork(processId, workTitle, idempotencyKey, isGeneralApproval.value ? { approver: approverId.value } : undefined)
      workId = String(created?.data?.id ?? '')
      if (!workId) throw new Error('后端未返回工作 ID')
      // 在途期间用户没切走才同步页面状态；切走了就只靠续作记录。
      if (processId === selectedProcessId.value) createdWorkId.value = workId
    }
    if (fields.value.length) {
      // 附件字段：把已上传的 FILE_FILE 附件 id 列表写回 values（后端 saveWorkData 接收）。
      const payload: Record<string, unknown> = { ...valuesSnapshot }
      for (const f of fields.value) {
        if (f.type !== 'attachment') continue
        const list = attachmentsSnapshot[f.key] ?? []
        payload[f.key] = list.map((a) => a.id).join(',')
      }
      await processApi.saveWorkData(workId, payload)
    }
    if (createdWorkId.value === workId) createdWorkId.value = ''
    dropPendingWorkIfOwned(processId, workId)
    clearStartIdempotencyKey(uni, processId)
    feedback.success('流程已发起')
    uni.setStorageSync('oa_process_active_tab', 'started')
    uni.switchTab({ url: '/pages/process/process' })
  } catch (e) {
    const reason = e instanceof Error ? e.message : '未知错误'
    // 服务端权威判定实例已不存在：续作记录失效，清掉后允许重新发起，
    // 否则重试永远保存到一个不存在的单上，用户也没有手动退出口。
    if (workId && isWorkGone(e)) {
      if (createdWorkId.value === workId) createdWorkId.value = ''
      dropPendingWorkIfOwned(processId, workId)
      clearStartIdempotencyKey(uni, processId)
      submitTip.value = `上次创建的工作实例已不存在（${reason}），已清除续作记录，可重新发起。`
      return
    }
    // 已建单时落盘（用快照，不用当前选中）：用户离开页面再回来仍能续作同一实例。
    if (workId) {
      savePendingWork(uni, {
        workId,
        processId,
        processName,
        title: workTitle,
        // 表单值与已上传附件一并落盘：否则恢复后重试会用空白值覆盖服务端数据。
        values: valuesSnapshot,
        attachments: attachmentsSnapshot,
      })
    }
    // 已建单时如实说明：流程已存在，只是表单数据没保存；再点一次只重试保存。
    submitTip.value = workId
      ? `流程已创建（${workId}），但表单保存失败：${reason}。再次点击「发起」只重试保存，不会重复建单。`
      : `发起失败：${reason}`
  } finally {
    submitting.value = false
  }
}

/** 只清自己的续作槽：槽里若已换成别的实例（并发 / 多标签页），不能误删（t50 F1）。 */
function dropPendingWorkIfOwned(processId: string, workId: string): void {
  const pending = readPendingWork(uni, processId)
  if (pending && pending.workId !== workId) return
  clearPendingWork(uni, processId)
}

/** 服务端明确说目标不存在（404）时才判定续作实例已失效。 */
function isWorkGone(error: unknown): boolean {
  return (error as { status?: unknown } | null | undefined)?.status === 404
}
function onFieldInput(field: MobileFormField, e: { detail: { value: string } }): void {
  values.value[field.key] = e.detail.value
  if (errors.value[field.key]) delete errors.value[field.key]
}
function onFieldSelect(field: MobileFormField, e: { detail: { value: number } }): void {
  const idx = Number(e.detail.value)
  values.value[field.key] = field.options[idx]?.value ?? ''
  if (errors.value[field.key]) delete errors.value[field.key]
}
function isCheckOn(field: MobileFormField, value: string): boolean {
  const cur = String(values.value[field.key] ?? '')
  return cur ? cur.split(',').includes(value) : false
}
function toggleCheck(field: MobileFormField, value: string): void {
  const parts = String(values.value[field.key] ?? '')
    .split(',')
    .filter(Boolean)
  const idx = parts.indexOf(value)
  if (idx >= 0) parts.splice(idx, 1)
  else parts.push(value)
  values.value[field.key] = parts.join(',')
  if (errors.value[field.key]) delete errors.value[field.key]
}

// ── 附件控件（P3/P4：上传落点 = 附件存储 FILE_FILE，非 x_file）────────────
function myFolder(): string {
  return session.user?.unique ?? ''
}
function pickAttachment(field: MobileFormField): void {
  if (field.readonly) return
  // 单槽在途守卫：上传中再开一个选择器，选完的文件会被 uploadAttachment 的守卫静默丢弃。
  if (uploadingKey.value) {
    uni.showToast({ title: '请等待当前附件上传完成', icon: 'none' })
    return
  }
  const picker = (uni as unknown as { chooseMessageFile?: (o: unknown) => void }).chooseMessageFile
  const useFilePicker = typeof picker === 'function'
  const onPicked = (path: string, name: string) => void uploadAttachment(field, path, name)
  if (useFilePicker) {
    picker({
      count: 1,
      type: 'file',
      success: (res: { tempFiles?: Array<{ path?: string; name?: string }> }) => {
        const f = res.tempFiles?.[0]
        if (f?.path) onPicked(f.path, f.name || 'file')
        else uni.showToast({ title: '未选择文件', icon: 'none' })
      },
      fail: () => uni.showToast({ title: '未选择文件', icon: 'none' }),
    })
  } else {
    uni.chooseImage({
      count: 1,
      success: (res) => {
        const f = res.tempFiles?.[0]
        if (f) onPicked(f.path, f.name || 'image')
        else uni.showToast({ title: '未选择文件', icon: 'none' })
      },
      fail: () => uni.showToast({ title: '未选择文件', icon: 'none' }),
    })
  }
}
async function uploadAttachment(field: MobileFormField, filePath: string, fileName: string): Promise<void> {
  // 函数级在途守卫：uploadingKey 是单槽，并发上传会互相覆盖，
  // 先完成的请求会把后一个的「上传中」状态提前清空。
  if (uploadingKey.value) return
  const folder = myFolder()
  if (!folder || !filePath) {
    uni.showToast({ title: '未登录或无文件', icon: 'none' })
    return
  }
  // issue-685：上传序号与发起时流程绑定，切走后旧结果不得写入新流程附件。
  const token = attachmentGate.begin()
  const processId = selectedProcessId.value
  uploadingKey.value = field.key
  try {
    const resp: { data?: { id?: string; name?: string } } = (await fileApi.upload(
      folder,
      filePath,
      fileName || 'file',
    )) as unknown as { data?: { id?: string; name?: string } }
    if (!attachmentGate.isLatest(token) || selectedProcessId.value !== processId) return
    const id = String(resp?.data?.id ?? '')
    if (!id) throw new Error('后端未返回附件 ID')
    const existing = attachments.value[field.key]
    if (existing) {
      existing.push({ id, name: resp?.data?.name || fileName })
    } else {
      attachments.value[field.key] = [{ id, name: resp?.data?.name || fileName }]
    }
    if (errors.value[field.key]) delete errors.value[field.key]
    uni.showToast({ title: '附件已上传', icon: 'success' })
  } catch (e) {
    if (attachmentGate.isLatest(token) && selectedProcessId.value === processId) {
      uni.showToast({ title: `附件上传失败：${e instanceof Error ? e.message : '未知'}`, icon: 'none' })
    }
  } finally {
    if (attachmentGate.isLatest(token)) uploadingKey.value = ''
  }
}
function removeAttachment(field: MobileFormField, id: string): void {
  if (field.readonly) return
  const list = attachments.value[field.key]
  if (!list) return
  const idx = list.findIndex((a) => a.id === id)
  if (idx >= 0) list.splice(idx, 1)
}
</script>


<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">发起</view>
      <view class="o2-title">发起流程</view>
      <view class="o2-subtitle">选择真实流程并按绑定表单填报</view>
    </view>
    <view class="start-section" role="region" aria-label="流程选择">
      <view class="card">
        <view class="card-title">选择流程</view>
        <view v-if="loading" class="ai-skeleton-list" aria-hidden="true">
          <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
          <view class="ai-skeleton-line short"></view>
        </view>
        <view v-else-if="processes.length === 0 && processError" class="o2-error-banner">
          <view class="o2-error-text">{{ processError }}</view>
          <view class="o2-retry" @tap="loadProcesses" role="button" tabindex="0" aria-label="重试加载流程列表" @keydown.enter.prevent="loadProcesses" @keydown.space.prevent="loadProcesses">重试</view>
        </view>
        <view v-else-if="processes.length === 0" class="o2-empty-guide">暂无可发起的流程</view>
        <view v-else class="proc-list">
          <view v-if="processError" class="o2-error-banner">
            <text class="o2-error-text">{{ processError }}</text>
            <view class="o2-retry" @tap="loadProcesses" role="button" tabindex="0" aria-label="重试加载流程列表" @keydown.enter.prevent="loadProcesses" @keydown.space.prevent="loadProcesses">重试</view>
          </view>
          <view
            v-for="p in processes"
            :key="p.id"
            class="o2-list-row"
            :class="{ 'is-active': selectedProcessId === p.id, disabled: submitting }"
            :aria-disabled="submitting"
            data-testid="h5-start-process-item"
            @tap="pickProcess(p)" role="button" tabindex="0" :aria-label="'选择流程 ' + p.name" @keydown.enter.prevent="pickProcess(p)" @keydown.space.prevent="pickProcess(p)"
          >
            <text class="proc-name" data-testid="h5-start-process-name">{{ p.name || '未命名流程' }}</text>
            <text v-if="p.createTime" class="proc-id" data-testid="h5-start-process-meta">{{ p.createTime }}</text>
          </view>
        </view>
      </view>
    </view>
    <view class="start-section" role="region" aria-label="工作信息">
      <view class="card">
        <view v-if="isGeneralApproval" class="field">
          <text class="label">审批人<span class="required">*</span></text>
          <picker v-if="approvers.length" :range="approvers.map((a) => a.name)" @change="onApproverChange">
            <view class="picker">{{ approvers.find((a) => a.id === approverId)?.name || '请选择审批人' }}</view>
          </picker>
          <text v-else class="o2-empty-hint">暂无可选审批人</text>
        </view>
        <view class="field">
          <text class="label">标题</text>
          <input v-model="title" class="o2-search-input" type="text" placeholder="工作标题（必填）" aria-label="流程标题" />
        </view>
      </view>

      <view v-if="!showForm && !formLoading && formError" class="card">
        <view class="o2-error-banner">
          <view class="o2-error-text">{{ formError }}</view>
          <view class="o2-retry" @tap="loadBoundForm(selectedProcessId)" role="button" tabindex="0" aria-label="重试加载表单" @keydown.enter.prevent="loadBoundForm(selectedProcessId)" @keydown.space.prevent="loadBoundForm(selectedProcessId)">重试</view>
        </view>
      </view>
      <view v-if="draftError || draftNotice" class="card">
        <view v-if="draftError" class="o2-error-banner" role="alert">
          <view class="o2-error-text">{{ draftError }}</view>
        </view>
        <view v-if="draftNotice" class="o2-empty-hint" role="status">{{ draftNotice }}</view>
      </view>
      <view v-if="showForm" class="card">
        <view class="card-title">填报表单</view>
        <view v-if="formLoading" class="ai-skeleton-list" aria-hidden="true">
          <view class="ai-skeleton-line"></view>
          <view class="ai-skeleton-line short"></view>
        </view>
        <template v-else>
          <view v-for="gLabel in groupOrder" :key="gLabel || 'default'" class="group">
            <view v-if="groupTitle(gLabel)" class="group-title">{{ groupTitle(gLabel) }}</view>
            <view v-for="f in fieldsInGroup(gLabel)" :key="f.id" class="field">
              <text class="label">
                {{ f.label }}<text v-if="f.required" class="req">*</text>
              </text>
              <!-- 文本 / 多行 / 富文本（移动端降级为多行文本） -->
              <input
                v-if="f.type === 'text'"
                class="o2-search-input"
                type="text"
                :placeholder="f.placeholder || '请输入'"
                :value="values[f.key]"
                :disabled="f.readonly"
                @input="onFieldInput(f, $event)"
              />
              <textarea
                v-else-if="f.type === 'textarea' || f.type === 'richtext'"
                class="textarea"
                :placeholder="f.placeholder || (f.type === 'richtext' ? '请输入内容（支持富文本）' : '请输入')"
                :value="values[f.key]"
                :disabled="f.readonly"
                @input="onFieldInput(f, $event)"
              />
              <!-- 数字 -->
              <input
                v-else-if="f.type === 'number'"
                class="o2-search-input"
                type="digit"
                :placeholder="f.placeholder || '请输入数字'"
                :value="values[f.key]"
                :disabled="f.readonly"
                @input="onFieldInput(f, $event)"
              />
              <!-- 日期 -->
              <input
                v-else-if="f.type === 'date'"
                class="o2-search-input"
                type="text"
                placeholder="YYYY-MM-DD"
                :value="values[f.key]"
                :disabled="f.readonly"
                @input="onFieldInput(f, $event)"
              />
              <!-- 下拉 -->
              <picker
                v-else-if="f.type === 'select'"
                :range="f.options.map((o) => o.label)"
                :value="Math.max(0, f.options.findIndex((o) => o.value === values[f.key]))"
                :disabled="f.readonly"
                @change="onFieldSelect(f, $event)"
              >
                <view class="picker">
                  {{ f.options.find((o) => o.value === values[f.key])?.label || '请选择' }}
                </view>
              </picker>
              <!-- 勾选（多选项） -->
              <view v-else-if="f.type === 'checkbox'" class="checks">
                <label v-for="o in f.options" :key="o.value" class="check">
                  <checkbox :checked="isCheckOn(f, o.value)" @tap="toggleCheck(f, o.value)" />
                  <text>{{ o.label }}</text>
                </label>
              </view>
              <!-- 附件（上传落点 = 附件存储 FILE_FILE） -->
              <view v-else-if="f.type === 'attachment'" class="attach">
                <view class="attach-list">
                  <view v-for="a in attachments[f.key] ?? []" :key="a.id" class="attach-item">
                    <text class="attach-name">📎 {{ a.name || a.id }}</text>
                    <text v-if="!f.readonly" class="attach-del" @tap="removeAttachment(f, a.id)">✕</text>
                  </view>
                  <text v-if="!(attachments[f.key] ?? []).length" class="attach-empty">未上传附件</text>
                </view>
                <button v-if="!f.readonly" class="attach-btn" :disabled="uploadingKey === f.key" @tap="pickAttachment(f)">
                  {{ uploadingKey === f.key ? '上传中…' : '+ 添加附件' }}
                </button>
              </view>
              <text v-if="errors[f.key]" class="err">{{ errors[f.key] }}</text>
            </view>
          </view>
        </template>
      </view>
    </view>
    <view class="start-section" role="region" aria-label="发起操作">
      <text v-if="submitTip" class="submit-tip">{{ submitTip }}</text>

      <button class="submit ai-brand-fill" :disabled="submitting || !selectedProcessId || !formResolved || !!formLoading || !!formError || !!uploadingKey" @tap="submit">
        {{ submitting ? '发起中…' : '发起' }}
      </button>
    </view>
  </view>
</template>

<script lang="ts">
// 草稿回填逻辑放在模板之后：R64 用绝对行号切片本文件模板区，脚本区任何新增都会整体下移行号。
type DraftResumeContext = {
  processes: { value: Array<{ id: string; name: string }> }
  title: { value: string }
  values: { value: Record<string, string> }
  fields?: { value: Array<{ key: string; type: string }> }
  attachments?: { value: Record<string, Array<{ id: string; name: string }>> }
  selectedProcessId: { value: string }
  selectedProcessName: { value: string }
  draftNotice: { value: string }
  draftError: { value: string }
  loadBoundForm: (processId: string) => Promise<void>
  loading?: { value: boolean }
  processError?: { value: string }
}

/** 草稿继续编辑：标题与表单 data 按草稿详情回填；失败显式报错，不静默。 */
async function loadDraft(id: string, ctx: DraftResumeContext): Promise<void> {
  ctx.draftError.value = ''
  ctx.draftNotice.value = ''
  try {
    const res = await draftApi.get(id)
    const payload = ((res as { data?: unknown })?.data ?? {}) as Record<string, unknown>
    const draftTitle = String(payload.title ?? '')
    const data = (payload.data ?? {}) as Record<string, unknown>
    const draftValues: Record<string, string> = {}
    for (const key of Object.keys(data)) draftValues[key] = String(data[key] ?? '')
    const draftProcessId = String(payload.process ?? '')
    ctx.title.value = draftTitle
    await applyDraft(draftProcessId, draftValues, ctx)
  } catch (e) {
    ctx.draftError.value = describeLoadError('草稿加载失败', e)
  }
}

/** 草稿的流程在可发起清单里才回填；找不到只提示，不凭空造流程。 */
async function applyDraft(draftProcessId: string, draftValues: Record<string, string>, ctx: DraftResumeContext): Promise<void> {
  const matched = ctx.processes.value.find((p) => p.id === draftProcessId)
  if (!matched) {
    // issue-678：清单仍在加载或请求失败时不下「不可发起」结论。
    if (!ctx.processes.value.length && (ctx.loading?.value || ctx.processError?.value)) return
    ctx.draftNotice.value = '已载入草稿，但草稿记录的流程当前不可发起，请重新选择流程'
    return
  }
  ctx.selectedProcessId.value = matched.id
  ctx.selectedProcessName.value = matched.name
  await ctx.loadBoundForm(matched.id)
  // issue-681：附件字段还原为可展示/可删除的附件列表，校验与提交都共用这份附件集合。
  if (ctx.attachments?.value) {
    ctx.attachments.value = {}
    for (const f of ctx.fields?.value ?? []) {
      if (f.type !== 'attachment') continue
      const raw = String(draftValues[f.key] ?? '').trim()
      if (raw) ctx.attachments.value[f.key] = raw.split(',').filter(Boolean).map((id) => ({ id, name: id }))
    }
  }
  ctx.values.value = { ...ctx.values.value, ...draftValues }
  ctx.draftNotice.value = '已载入草稿，已按草稿记录选中流程，请核对内容后发起'
}
</script>

<style scoped>
.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 24rpx;
  box-sizing: border-box;
}
.card {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 28rpx;
  margin-bottom: 24rpx;
}
.card-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
  margin-bottom: 20rpx;
}
.group {
  margin-bottom: 8rpx;
}
.group-title {
  font-size: 26rpx;
  font-weight: 600;
  color: var(--color-primary);
  margin: 8rpx 0 16rpx;
  padding-left: 8rpx;
  border-left: 6rpx solid var(--color-primary);
}
.proc-list {
  display: flex;
  flex-direction: column;
  gap: 12rpx;
}
.proc-item {
  padding: 20rpx;
  border: 1px solid var(--color-border);
  border-radius: 12rpx;
  color: var(--color-text-secondary);
  font-size: 28rpx;
}
.proc-name { display: block; color: var(--color-text-primary); font-weight: 600; }
.proc-list .o2-list-row.disabled {
  opacity: 0.6;
}
.proc-id { display: block; margin-top: 6rpx; font-size: 22rpx; color: var(--color-text-muted); }
.proc-item.on {
  border-color: var(--color-primary);
  color: var(--color-primary);
  background: var(--color-primary-soft);
  font-weight: 600;
}
.tip {
  color: var(--color-text-secondary);
  font-size: 26rpx;
  padding: 20rpx 0;
}
.error-text {
  margin-bottom: 10px;
  line-height: 1.5;
}
.error-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--color-error-bg);
  color: var(--color-error);
  font-size: 13px;
}
.error-banner .error-text {
  margin-bottom: 0;
}
.retry-btn {
  flex: none;
  padding: 4px 12px;
  border-radius: 12px;
  border: 1px solid var(--color-error);
  color: var(--color-error);
  font-size: 13px;
}
.field {
  margin-bottom: 24rpx;
}
.label {
  font-size: 26rpx;
  color: var(--color-text-secondary);
  display: block;
  margin-bottom: 10rpx;
}
.req {
  color: var(--color-error);
}
.input,
.textarea {
  width: 100%;
  box-sizing: border-box;
  border: 1px solid var(--color-border);
  border-radius: 12rpx;
  padding: 18rpx;
  font-size: 28rpx;
  background: var(--color-bg-page);
}
.textarea {
  min-height: 140rpx;
}
.picker {
  border: 1px solid var(--color-border);
  border-radius: 12rpx;
  padding: 18rpx;
  font-size: 28rpx;
  background: var(--color-bg-page);
  color: var(--color-text-primary);
}
.checks {
  display: flex;
  flex-wrap: wrap;
  gap: 16rpx;
}
.check {
  display: flex;
  align-items: center;
  gap: 8rpx;
  font-size: 26rpx;
  color: var(--color-text-secondary);
}
.attach {
  display: flex;
  flex-direction: column;
  gap: 12rpx;
}
.attach-list {
  display: flex;
  flex-direction: column;
  gap: 8rpx;
}
.attach-item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  border: 1px solid var(--color-border);
  border-radius: 10rpx;
  padding: 12rpx 16rpx;
  background: var(--color-bg-page);
}
.attach-name {
  font-size: 26rpx;
  color: var(--color-text-primary);
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.attach-del {
  color: var(--color-error);
  font-size: 28rpx;
  padding: 0 8rpx;
}
.attach-empty {
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.attach-btn {
  font-size: 26rpx;
  color: var(--color-primary);
  background: var(--color-primary-soft);
  border: 1px dashed var(--color-primary);
  border-radius: 10rpx;
}
.err {
  color: var(--color-error);
  font-size: 24rpx;
}
.submit-tip {
  display: block;
  color: var(--color-error);
  font-size: 26rpx;
  margin-bottom: 16rpx;
  padding: 0 8rpx;
}
.submit {
  background: var(--color-primary);
  color: var(--color-surface);
  border-radius: 12rpx;
  font-size: 32rpx;
}
.submit[disabled] {
  opacity: 0.5;
}
</style>
