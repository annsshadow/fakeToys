<template>
  <div class="start-process page-shell" data-testid="start-process-view">
    <PageHeader title="发起流程" subtitle="选择申请类型，填写内容并指定一位审批人。提交后可在「我发起的」跟踪进度。" />
    <div class="start-process-master">
      <section class="o2-card process-panel" role="region" aria-label="可发起流程">
        <div class="o2-panel-head">
          <h2>可发起流程</h2>
          <span class="o2-panel-head__meta">{{ processes.length }} 个</span>
        </div>
        <form class="o2-searchbar" @submit.prevent>
          <span class="o2-searchbar__field">
            <label class="o2-searchbar__label" for="start-process-q">搜索流程</label>
            <input id="start-process-q" v-model="processKeyword" aria-label="搜索流程" placeholder="按名称搜索流程" />
          </span>
        </form>
        <p v-if="processesQuery.isLoading.value" role="status" class="sp-state">加载中...</p>
        <div v-else-if="processesError" role="alert" class="sp-state sp-error">
          <span>{{ processesError }}</span>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reloadProcesses">重试</button>
        </div>
        <p v-else-if="filteredProcesses.length === 0" role="status" class="sp-state">{{ processes.length ? '没有匹配的流程' : '暂无可发起的流程' }}</p>
        <ul v-else class="process-list">
          <li v-for="p in filteredProcesses" :key="p.id">
            <button
              type="button"
              class="process-item"
              :class="{ active: selectedProcessId === p.id }"
              :aria-current="selectedProcessId === p.id ? 'true' : undefined"
              :disabled="launchCommitted || submitting"
              @click="pickProcess(p)"
            >
              <span class="process-name">{{ p.displayName }}</span>
              <span class="sp-hint">{{ p.form ? '填写业务表单' : '填写申请事由' }} · 单人审批</span>
              <span class="process-time">{{ p.createTime ? formatBusinessDateTime(p.createTime) : '—' }}</span>
            </button>
          </li>
        </ul>
      </section>
      <section class="o2-card form-panel" role="region" aria-label="流程表单">
        <div class="o2-panel-head">
          <h2>{{ selectedProcessId ? selectedProcessName : '流程表单' }}</h2>
          <span class="o2-panel-head__meta">{{ selectedProcessId ? '* 为必填项' : '未选择流程' }}</span>
        </div>
        <div v-if="draftError" role="alert" class="sp-state sp-error" data-testid="start-draft-error">{{ draftError }}</div>
        <div v-if="draftNotice" class="sp-draft-notice" role="status" data-testid="start-draft-notice">
          <NoticeBar tone="info" :text="draftNotice" />
          <router-link to="/approval/draft">前往草稿箱</router-link>
        </div>
        <p v-if="!selectedProcessId" role="status" class="sp-state">从左侧选择要发起的流程</p>
        <template v-else>
          <label class="sp-field">
            <span class="sp-field-label">事项标题<span class="required" aria-hidden="true">*</span></span>
            <input v-model="title" aria-label="事项标题" placeholder="填写事项标题" maxlength="500" :disabled="launchCommitted || submitting" />
          </label>
          <p v-if="formQuery.isLoading.value" role="status" class="sp-state">表单加载中...</p>
          <div v-else-if="formError" role="alert" class="sp-state sp-error">
            <span>{{ formError }}</span>
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="retryForm">重试</button>
          </div>
          <p v-else-if="formFlag && !definition" role="alert" class="sp-error">绑定的表单没有可用字段，请联系管理员。</p>
          <label v-else-if="!definition" class="sp-field">
            <span class="sp-field-label">申请事由</span>
            <textarea v-model="values.reason" aria-label="申请事由" rows="4" placeholder="说明申请背景、具体需求和期望完成时间" :disabled="submitting || launchCommitted" />
          </label>
          <template v-else>
            <XformRuntime v-if="runtimeDefinition" :definition="runtimeDefinition" v-model="values" :errors="errors" />
            <div v-for="m in attachmentModules" :key="m.id" class="sp-field attachment-field">
              <span class="sp-hint">附件上传至个人文件根目录</span>
              <span class="sp-field-label">{{ moduleLabel(m) }}<span v-if="m.required" class="required" aria-hidden="true">*</span></span>
              <input
                :id="'attachment-input-' + m.id"
                type="file"
                :aria-label="'上传附件 ' + moduleLabel(m)"
                :disabled="uploadingKey !== ''"
                @change="uploadAttachment(m, $event)"
              />
              <p v-if="uploadingKey === fieldKey(m)" role="status" class="sp-hint">附件上传中...</p>
              <ul v-if="attachments[fieldKey(m)]?.length" class="attachment-list">
                <li v-for="a in attachments[fieldKey(m)]" :key="a.id">
                  <span class="attachment-name">{{ a.name }}</span>
                  <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="removeAttachment(m, a.id)">移除</button>
                </li>
              </ul>
              <p v-if="errors[fieldKey(m)]" class="sp-field-error" role="alert">{{ errors[fieldKey(m)] }}</p>
            </div>
          </template>
          <section class="sp-field" aria-label="指定审批人">
            <span class="sp-field-label">审批人<span class="required" aria-hidden="true">*</span></span>
            <OrganizationSelector v-model="approver" mode="single" :types="['person']" :searcher="searchApprovers"
              placeholder="按姓名或完整账号搜索" :disabled="submitting || launchCommitted" />
          </section>
          <div v-if="submitError" role="alert" class="sp-state sp-error" data-testid="start-submit-error">{{ submitError }}</div>
          <p v-if="submitNotice" role="status" class="sp-state">{{ submitNotice }}</p>
          <div class="sp-actions">
            <button
              type="button"
              class="o2-btn o2-btn--ghost"
              :disabled="savingDraft || submitting || launchCommitted || !!uploadingKey"
              :aria-busy="savingDraft ? 'true' : undefined"
              @click="saveDraft"
            >
              {{ savingDraft ? '保存中…' : '保存草稿' }}
            </button>
            <button
              type="button"
              class="o2-btn o2-btn--primary"
              :disabled="submitting"
              :aria-busy="submitting ? 'true' : undefined"
              @click="submit"
            >
              {{ submitting ? (launchCommitted ? '保存中…' : '发起中…') : launchCommitted ? '重试保存表单' : '发起流程' }}
            </button>
          </div>
        </template>
      </section>
    </div>
  </div>
</template>
<script setup lang="ts">
import { contentCenterService, draftService, processStartService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { NoticeBar, OrganizationSelector, type OrganizationSelectorItem, PageHeader } from '@oa4rust/ui'
import XformRuntime from '../components/XformRuntime.vue'
import { initialFormValues, parseFormDefinition, validateFormValues } from '../contracts/xform'
import type { FormValue, XformDefinition, XformLayout, XformModule } from '../contracts/xform'
import { describeFailure, requireSuccess } from './envelopeGuard'
import { displayProcessName } from '../utils/processTitle'
import { formatBusinessDateTime } from '../utils/date'

interface ProcessRow { id: string; displayName: string; form: string; createTime: string }
interface AttachmentRef { id: string; name: string }

const router = useRouter()
const route = useRoute()
const qc = useQueryClient()

function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as { data?: { data?: unknown } } | undefined)?.data?.data ?? (value as { data?: unknown } | undefined)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}

// ── 可发起流程清单：loading / error / empty / list 四态 ──────────────────────
const processKeyword = ref('')
const processesQuery = useQuery({
  queryKey: ['r44', 'process', 'startable'],
  queryFn: async () => requireSuccess(await processStartService.startableProcesses()) as unknown,
})
const processes = computed<ProcessRow[]>(() =>
  asRows(processesQuery.data.value)
    .map((row) => ({
      id: String(row.id ?? ''),
      displayName: displayProcessName(String(row.name ?? row.processName ?? '')),
      form: String(row.form ?? ''),
      createTime: row.createTime ? formatBusinessDateTime(row.createTime) : '',
    }))
    .filter((p) => p.id),
)
const filteredProcesses = computed(() => {
  const kw = processKeyword.value.trim().toLowerCase()
  return kw ? processes.value.filter((p) => p.displayName.toLowerCase().includes(kw)) : processes.value
})
const processesError = computed(() => {
  const e: unknown = processesQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reloadProcesses(): void { void processesQuery.refetch() }

// ── 选中流程 → 流程定义 → 绑定表单 ─────────────────────────────────────────
const selectedProcessId = ref('')
const selectedProcessName = ref('')
const title = ref('')

const formFlag = computed(() => processes.value.find((row) => row.id === selectedProcessId.value)?.form ?? '')
const approver = ref<OrganizationSelectorItem[]>([])
async function searchApprovers(_type: string, keyword: string): Promise<OrganizationSelectorItem[]> {
  const rows = asRows(requireSuccess(await processStartService.approvers(keyword.trim())))
  return rows.map((row) => ({ id: String(row.id), name: String(row.name || row.id), type: 'person' }))
}

const formQuery = useQuery({
  queryKey: computed(() => ['r44', 'process', 'form', formFlag.value]),
  queryFn: async () => requireSuccess(await processStartService.getFormDefinition(formFlag.value)) as unknown,
  enabled: computed(() => formFlag.value !== ''),
})
const formError = computed(() => {
  const e: unknown = formQuery.error.value
  return e instanceof Error ? e.message : ''
})
function retryForm(): void { void formQuery.refetch() }

const definition = computed<XformDefinition | null>(() => {
  const body = formQuery.data.value as { data?: unknown } | undefined
  if (body === undefined || body === null) return null
  const parsed = parseFormDefinition(body?.data ?? body)
  return Object.keys(parsed.moduleList).length ? parsed : null
})

const values = ref<Record<string, FormValue>>({})
const errors = ref<Record<string, string>>({})
// 草稿回填状态先于 definition watcher 声明：immediate 回调会立即读取它。
const draftForm = ref<{ title: string; data: Record<string, FormValue> } | null>(null)
// 草稿里的表单值单独留一份，直到用户显式换流程：definition watcher 会在定义到达时
// 重算 values，若草稿已经先应用，单靠 draftForm（应用后即清空）会被那次重算冲掉。
const draftValues = ref<Record<string, FormValue> | null>(null)
watch(definition, (def) => {
  values.value = { ...(def ? initialFormValues(def) : {}), ...(draftValues.value ?? {}) }
  errors.value = {}
  // 草稿值在表单定义就绪后再叠加，避免被 initialFormValues 覆盖。
  applyDraftToForm()
}, { immediate: true })

// ── 附件控件：XformRuntime 无附件控件，这里单独渲染并复用文件上传门面 ──────
const ATTACHMENT_TYPES = ['attachment', 'oofiles', 'file', 'upload', 'image', 'signature']
function isAttachmentModule(module: XformModule): boolean { return ATTACHMENT_TYPES.includes(module.type.toLowerCase()) }
function moduleLabel(module: XformModule): string { return String(module.label || module.name || module.id) }
function fieldKey(module: XformModule): string { return String(module.name || module.key || module.id) }

const attachmentModules = computed<XformModule[]>(() => {
  const def = definition.value
  if (!def) return []
  const ordered = def.layouts.desktop.root.map((id) => def.moduleList[id]).filter(Boolean)
  const all = ordered.length ? ordered : Object.values(def.moduleList)
  return all.filter((m) => !m.hidden && isAttachmentModule(m))
})
const attachmentIds = computed(() => new Set(attachmentModules.value.map((m) => m.id)))
const runtimeDefinition = computed<XformDefinition | null>(() => {
  const def = definition.value
  if (!def) return null
  const pick = (layout: XformLayout): XformLayout => ({ ...layout, root: layout.root.filter((id) => !attachmentIds.value.has(id)) })
  return {
    ...def,
    moduleList: Object.fromEntries(Object.entries(def.moduleList).filter(([id]) => !attachmentIds.value.has(id))),
    layouts: { desktop: pick(def.layouts.desktop), mobile: pick(def.layouts.mobile) },
  }
})

const attachments = ref<Record<string, AttachmentRef[]>>({})
const uploadingKey = ref('')
// issue-684：每次切换流程递增序号，旧上传成功/失败只能归属发起它的表单。
let formGeneration = 0
/** issue-680：从草稿表单值还原附件列表，显示占位名并保证追加上传不丢失旧 ID。 */
function attachmentsFromValues(formValues: Record<string, FormValue>): Record<string, AttachmentRef[]> {
  const result: Record<string, AttachmentRef[]> = {}
  for (const module of attachmentModules.value) {
    const key = fieldKey(module)
    const raw = String(formValues[key] ?? '').trim()
    if (raw) result[key] = raw.split(',').filter(Boolean).map((id) => ({ id, name: id }))
  }
  return result
}
async function uploadAttachment(module: XformModule, event: Event): Promise<void> {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  if (!file) return
  const key = fieldKey(module)
  const generation = formGeneration
  const processId = selectedProcessId.value
  uploadingKey.value = key
  try {
    const formData = new FormData()
    formData.append('file', file)
    const response = (await contentCenterService.uploadFile(formData)) as { data?: { id?: string; name?: string } }
    if (generation !== formGeneration || selectedProcessId.value !== processId) return
    const id = String(response?.data?.id ?? '')
    if (!id) throw new Error('后端未返回附件 ID')
    const list = [...(attachments.value[key] ?? []), { id, name: String(response?.data?.name ?? file.name) }]
    attachments.value = { ...attachments.value, [key]: list }
    values.value = { ...values.value, [key]: list.map((a) => a.id).join(',') }
    if (errors.value[key]) {
      const next = { ...errors.value }
      delete next[key]
      errors.value = next
    }
  } catch (error) {
    if (generation === formGeneration && selectedProcessId.value === processId) {
      errors.value = { ...errors.value, [key]: describeFailure('附件上传失败', error) }
    }
  } finally {
    if (generation === formGeneration) uploadingKey.value = ''
    input.value = ''
  }
}
function removeAttachment(module: XformModule, id: string): void {
  const key = fieldKey(module)
  const list = (attachments.value[key] ?? []).filter((a) => a.id !== id)
  attachments.value = { ...attachments.value, [key]: list }
  values.value = { ...values.value, [key]: list.map((a) => a.id).join(',') }
}

// ── 提交：startWork → saveWorkData，busy 防重入，失败保留后端信封原文 ───────
const submitting = ref(false)
const submitError = ref('')
const submitNotice = ref('')
/**
 * t122 H2：startWork 一旦成功就持有 workId；此后只允许重试保存，
 * 绝不再次 startWork（否则会产生重复工作单）。流程与标题同时锁定。
 */
const createdWorkId = ref('')
let submissionKey = ''
const launchCommitted = computed(() => createdWorkId.value !== '')
function pickProcess(p: ProcessRow): void {
  if (launchCommitted.value || submitting.value) return
  if (p.id === selectedProcessId.value) return
  formGeneration += 1
  selectedProcessId.value = p.id
  selectedProcessName.value = p.displayName
  title.value = ''
  approver.value = []
  submissionKey = ''
  values.value = {}
  errors.value = {}
  attachments.value = {}
  uploadingKey.value = ''
  draftValues.value = null
  submitError.value = ''
  submitNotice.value = ''
  // issue-686：两流程复用同一 formFlag 时 definition 不变，切换仍需按当前定义恢复默认值。
  if (definition.value) values.value = { ...initialFormValues(definition.value) }
  // 从草稿箱继续编辑时，重新选中流程后仍保留草稿标题（表单值由 applyDraftToForm 叠加）。
  if (draftForm.value?.title) title.value = draftForm.value.title
}
/** 工作单已创建后的成功收尾：提示、刷新列表、跳转我发起的。 */
async function finishCreatedWork(): Promise<void> {
  submitNotice.value = '流程已发起'
  await qc.invalidateQueries({ queryKey: ['r9', 'approval', 'started'] })
  await router.push('/approval/started')
}

/** 只重试保存：绝不再次 startWork。 */
async function retrySaveWorkData(): Promise<void> {
  const workId = createdWorkId.value
  if (!workId || submitting.value) return
  submitting.value = true
  submitError.value = ''
  try {
    await saveCreatedWorkData(workId, definition.value)
    await finishCreatedWork()
  } catch (error) {
    submitError.value = describeFailure('已发起，但表单数据保存失败', error)
  } finally {
    submitting.value = false
  }
}

async function submit(): Promise<void> {
  if (submitting.value) return
  if (createdWorkId.value) {
    await retrySaveWorkData()
    return
  }
  submitError.value = ''
  submitNotice.value = ''
  if (!selectedProcessId.value) { submitError.value = '请先选择流程'; return }
  if (!title.value.trim()) { submitError.value = '请填写事项标题'; return }
  const reviewer = approver.value[0]?.id
  if (!reviewer) { submitError.value = '请选择审批人'; return }
  if (uploadingKey.value || savingDraft.value) { submitError.value = '请等待上传或保存完成'; return }
  const def = definition.value
  errors.value = def ? validateFormValues(def, values.value) : {}
  if (Object.keys(errors.value).length) { submitError.value = '请先修正表单校验错误'; return }
  // t122 H2：def 未就绪而 values 非空时先拦住，不发起也不静默丢数据。
  if (formFlag.value && (!def || formError.value || formQuery.isLoading.value)) {
    submitError.value = '表单定义未就绪，无法保存表单数据，请稍后重试'
    return
  }
  submitting.value = true
  try {
    submissionKey ||= crypto.randomUUID()
    const created = requireSuccess(await processStartService.startWork(selectedProcessId.value, title.value.trim(), {
      approver: reviewer, formData: def ? { ...values.value } : { reason: '', ...values.value }, idempotencyKey: submissionKey,
    })) as { data?: { id?: string; formSaved?: boolean } }
    const workId = String(created?.data?.id ?? '')
    if (!workId) throw new Error('后端未返回工作 ID')
    createdWorkId.value = workId
    if (!created.data?.formSaved) await saveCreatedWorkData(workId, def)
    await finishCreatedWork()
  } catch (error) {
    if (createdWorkId.value) {
      submitError.value = describeFailure('已发起，但表单数据保存失败', error)
    } else {
      submitError.value = describeFailure('发起失败', error)
    }
  } finally {
    submitting.value = false
  }
}
/**
 * 保存已创建工作的表单数据；def 未就绪而 values 非空时不得静默跳过（会丢用户输入）。
 * 定义在 submit 之后：源码顺序守卫要求 startWork 先于 saveWorkData 出现。
 */
async function saveCreatedWorkData(workId: string, def: XformDefinition | null): Promise<void> {
  if (!def) {
    if (Object.keys(values.value).length) throw new Error('表单定义未就绪，无法保存表单数据')
    return
  }
  if (!Object.keys(def.moduleList).length) return
  await processStartService.saveWorkData(workId, { ...values.value })
}
// ── 草稿：保存（只写草稿表，不创建工作）与从草稿箱继续编辑（?draft=<id>） ──────
const savingDraft = ref(false)
const draftError = ref('')
const draftNotice = ref('')

/** 表单定义就绪后把草稿值叠加到默认值上；只叠加一次，之后不覆盖用户输入。 */
function applyDraftToForm(): void {
  const draft = draftForm.value
  const def = definition.value
  if (!draft || !def) return
  values.value = { ...initialFormValues(def), ...draft.data }
  // issue-680：附件值与附件列表同源恢复，追加上传/移除时保留草稿已有 ID。
  attachments.value = attachmentsFromValues(values.value)
  draftForm.value = null
}

async function saveDraft(): Promise<void> {
  if (savingDraft.value) return
  draftError.value = ''
  draftNotice.value = ''
  if (!selectedProcessId.value) { draftError.value = '请先选择流程'; return }
  if (!title.value.trim()) { draftError.value = '请填写事项标题'; return }
  savingDraft.value = true
  try {
    requireSuccess(await draftService.save(title.value.trim(), selectedProcessId.value, selectedProcessName.value, { ...values.value }))
    draftNotice.value = '已保存到草稿箱'
  } catch (error) {
    draftError.value = describeFailure('保存草稿失败', error)
  } finally {
    savingDraft.value = false
  }
}

const draftProcessId = ref('')
const draftProcessName = ref('')
const draftAutoSelected = ref(false)
/** 草稿记录的流程只在已加载清单里匹配成功时自动选中；匹配不到只如实提示，不凭空造流程。 */
function selectDraftProcess(): void {
  const target = draftProcessId.value
  if (!target || draftAutoSelected.value) return
  const matched = processes.value.find((p) => p.id === target)
  if (!matched) {
    // 流程清单还在加载时先不下结论，等 watch(processes) 加载完再来一次。
    if (processesQuery.isLoading.value) return
    draftNotice.value = '已载入草稿，但草稿记录的流程当前不可发起，请重新选择流程'
    return
  }
  draftAutoSelected.value = true
  selectedProcessId.value = matched.id
  selectedProcessName.value = matched.displayName || draftProcessName.value
  draftNotice.value = '已载入草稿，已按草稿记录选中流程，请核对内容后发起'
  // 表单定义已就绪时立即叠加草稿值；否则由 watch(definition) 在定义到达后叠加。
  if (definition.value) applyDraftToForm()
}
watch(processes, selectDraftProcess)

async function loadDraft(id: string): Promise<void> {
  if (!id) return
  draftError.value = ''
  draftNotice.value = ''
  try {
    const response = (await draftService.get(id)) as { data?: { title?: string; xtitle?: string; process?: string; xprocess?: string; processName?: string; xprocessName?: string; data?: unknown } }
    const payload = response?.data ?? {}
    const raw = payload.data
    const data = raw && typeof raw === 'object' && !Array.isArray(raw) ? (raw as Record<string, FormValue>) : {}
    const draftTitle = String(payload.title ?? payload.xtitle ?? '')
    draftForm.value = { title: draftTitle, data }
    draftValues.value = data
    if (draftTitle) title.value = draftTitle
    if (definition.value) applyDraftToForm()
    else {
      values.value = data
      attachments.value = attachmentsFromValues(data)
    }
    draftProcessId.value = String(payload.process ?? payload.xprocess ?? '')
    draftProcessName.value = String(payload.processName ?? payload.xprocessName ?? '')
    selectDraftProcess()
  } catch (error) {
    draftError.value = describeFailure('草稿加载失败', error)
  }
}

onMounted(() => {
  const raw = route.query.draft
  const id = Array.isArray(raw) ? String(raw[0] ?? '') : String(raw ?? '')
  if (id) void loadDraft(id)
})
</script>
<style scoped>
.start-process-master { display: grid; grid-template-columns: minmax(240px, 320px) minmax(0, 1fr); gap: var(--space-4); align-items: start; }
.process-list { display: flex; flex-direction: column; gap: 2px; margin: var(--space-2) 0 0; padding: 0; list-style: none; max-height: calc(100vh - 260px); overflow: auto; }
.process-item { display: flex; flex-direction: column; gap: 2px; width: 100%; min-width: 0; padding: var(--space-2) var(--space-3); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--ink-secondary); text-align: left; cursor: pointer; }
.process-item:hover { background: var(--surface-2); color: var(--ink); }
.process-item.active { background: var(--brand-soft); color: var(--brand); font-weight: var(--font-weight-semibold); }
.process-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.process-time { font-size: var(--font-size-xs); color: var(--ink-muted); }
.form-panel { display: flex; flex-direction: column; gap: var(--space-3); }
.sp-state { margin: 0; padding: var(--space-3); color: var(--ink-secondary); }
.sp-error { display: flex; flex-wrap: wrap; gap: var(--space-3); align-items: center; color: var(--color-error); }
.sp-field { display: flex; flex-direction: column; gap: var(--space-1); }
.sp-field-label { color: var(--ink-secondary); font-size: var(--font-size-xs); }
.sp-field input, .sp-field textarea { box-sizing: border-box; width: 100%; padding: 9px 10px; border: 1px solid var(--border-subtle); border-radius: var(--radius-sm); background: var(--surface-2); color: var(--ink); font: inherit; resize: vertical; }
.attachment-field { padding: var(--space-2); border: 1px dashed var(--hairline); border-radius: var(--radius-sm); }
.attachment-list { display: flex; flex-direction: column; gap: var(--space-1); margin: 0; padding: 0; list-style: none; }
.attachment-list li { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
.attachment-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.sp-hint { margin: 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
.sp-field-error { margin: 0; color: var(--color-error); font-size: var(--font-size-xs); }
.sp-actions { display: flex; gap: var(--space-2); justify-content: flex-end; }
.sp-draft-notice { display: flex; flex-wrap: wrap; gap: var(--space-2); align-items: center; color: var(--ink-secondary); font-size: var(--font-size-sm); }
.required { color: var(--color-error); }
@media (max-width: 960px) { .start-process-master { grid-template-columns: minmax(0, 1fr); } }
</style>
