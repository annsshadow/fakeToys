<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="automation-rules page-shell" data-testid="automation-admin-view">
    <PageHeader title="自动化规则" subtitle="审批完成后自动执行动作。规则管理仅对管理员开放。" />

    <template v-if="isAdmin">
      <div class="ar-toolbar">
        <button type="button" class="o2-btn o2-btn--primary" data-testid="automation-create-entry" @click="openCreate">
          新建规则
        </button>
        <button type="button" class="o2-btn o2-btn--ghost" :disabled="loading" @click="load">刷新</button>
      </div>

      <div class="ar-global" data-testid="automation-global-bar">
        <span class="ar-global-label">全局自动化</span>
        <button
          type="button"
          class="o2-btn o2-btn--ghost"
          data-testid="automation-global-switch"
          aria-label="切换全局自动化"
          :disabled="globalSwitching || loading"
          @click="toggleGlobal"
        >
          {{ globalSwitching ? '切换中…' : (globalEnabled ? '已启用' : '已停用') }}
        </button>
        <span v-if="!globalEnabled" class="ar-global-hint" role="status">关闭后审批完成不会再触发自动化动作</span>
        <span v-if="globalSwitchError" class="error-msg" role="alert" data-testid="automation-global-error">{{ globalSwitchError }}</span>
      </div>

      <form v-if="formOpen" class="o2-card ar-form" data-testid="automation-rule-form" @submit.prevent="submitForm">
        <h2 class="ar-form-title">{{ editingId === null ? '新建规则' : `编辑规则 #${editingId}` }}</h2>

        <label class="ar-field" for="automation-name">名称</label>
        <input id="automation-name" v-model="form.name" :disabled="editing" placeholder="例如：审批完成后通知群" />

        <label class="ar-field" for="automation-event">触发事件</label>
        <select id="automation-event" v-model="form.eventType" :disabled="editing">
          <option value="task_completed">task_completed（任务完成）</option>
        </select>

        <label class="ar-field" for="automation-action">动作类型</label>
        <select id="automation-action" v-model="form.actionType" :disabled="editing">
          <option value="webhook">webhook</option>
          <option value="message">message</option>
        </select>

        <template v-if="form.actionType === 'webhook'">
          <label class="ar-field" for="automation-url">回调地址</label>
          <input id="automation-url" v-model="form.url" :disabled="editing" placeholder="https://example.com/hook" />
        </template>
        <template v-else>
          <label class="ar-field" for="automation-title">消息标题</label>
          <input id="automation-title" v-model="form.title" :disabled="editing" />
          <label class="ar-field" for="automation-body">消息正文</label>
          <textarea id="automation-body" v-model="form.body" :disabled="editing" rows="3" />
        </template>

        <label class="ar-enabled">
          <input v-model="form.enabled" type="checkbox" :disabled="!editing" />
          启用
        </label>
        <p v-if="!editing" class="ar-hint">后端创建接口不接受 enabled，新规则默认启用；创建后可在此切换。</p>
        <p v-else class="ar-hint">后端更新接口目前只接受 enabled，其余字段不可修改。</p>

        <p v-if="formError" class="error-msg" role="alert" data-testid="automation-form-error">{{ formError }}</p>

        <div class="ar-form-actions">
          <button type="submit" class="o2-btn o2-btn--primary" :disabled="saving">
            {{ saving ? '保存中…' : '保存' }}
          </button>
          <button type="button" class="o2-btn o2-btn--ghost" @click="closeForm">取消</button>
        </div>
      </form>

      <AsyncState :loading="loading" :error="loadError" @retry="load" />
      <EmptyState
        v-if="!loading && !loadError && !rules.length"
        title="暂无自动化规则"
        description="创建规则后，审批完成会自动执行动作。"
      />
      <DataTable
        v-else-if="rules.length"
        :columns="columns"
        :rows="tableRows"
        :row-key="(row) => String(row.id ?? '')"
        :table-attrs="{ 'data-testid': 'automation-rule-table' }"
        :row-attrs="() => ({ 'data-testid': 'automation-rule-row' })"
      >
        <template #cell-name="{ row }"><span class="o2-cell-strong">{{ rowName(row) }}</span></template>
        <template #cell-event="{ row }">{{ rowEvent(row) }}</template>
        <template #cell-action="{ row }">{{ rowAction(row) }}</template>
        <template #cell-enabled="{ row }">{{ rowEnabled(row) }}</template>
        <template #actions="{ row }">
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :aria-label="'编辑规则 ' + rowName(row)" @click="editRow(row)">编辑</button>
          <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :aria-label="'删除规则 ' + rowName(row)" @click="deleteRow(row)">删除</button>
        </template>
      </DataTable>

      <ConfirmDialog
        :open="deleteTarget !== null"
        title="确认删除"
        :message="deleteTarget ? `删除规则「${deleteTarget.name}」后不可恢复。` : ''"
        confirm-text="删除"
        tone="danger"
        :busy="deleting"
        @confirm="doDelete"
        @cancel="cancelDelete"
      />
    </template>

    <EmptyState v-else title="仅管理员可访问" description="当前账号没有管理自动化规则的权限。" />
  </div>
</template>

<script setup lang="ts">
import { approvalTaskService, type AutomationRule } from '../../../../packages/apis/src/domainFacades'
import { useSession } from '@oa4rust/sdk/vue'
import { PageHeader, AsyncState, EmptyState, ConfirmDialog, DataTable } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { computed, onMounted, reactive, ref } from 'vue'
import { toast } from '../utils/toast'

const session = useSession()
const isAdmin = computed(() =>
  (session.state.user?.roles ?? []).some((role) => String(role).toLowerCase() === 'admin'),
)

const columns: TableColumn[] = [
  { key: 'name', label: '名称' },
  { key: 'event', label: '触发事件' },
  { key: 'action', label: '动作' },
  { key: 'enabled', label: '启用' },
]
const tableRows = computed<Record<string, unknown>[]>(() => rules.value as unknown as Record<string, unknown>[])
function rowName(row: Record<string, unknown>): string { return String(row.name ?? '') }
function rowEvent(row: Record<string, unknown>): string { return String(row.event ?? '') }
function rowAction(row: Record<string, unknown>): string { return describeAction(row as unknown as AutomationRule) }
function rowEnabled(row: Record<string, unknown>): string { return row.enabled ? '已启用' : '已停用' }
function editRow(row: Record<string, unknown>): void { openEdit(row as unknown as AutomationRule) }
function deleteRow(row: Record<string, unknown>): void { askDelete(row as unknown as AutomationRule) }

const rules = ref<AutomationRule[]>([])
const loading = ref(false)
const loadError = ref('')
const globalEnabled = ref(true)
const globalSwitching = ref(false)
const globalSwitchError = ref('')

function describeError(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

async function load(): Promise<void> {
  loading.value = true
  loadError.value = ''
  try {
    const response: any = await approvalTaskService.listAutomationRules()
    // 兼容 ActionResult 直接携带 data 与再包一层 data 两种信封。
    const data = response?.data?.rules ? response.data : (response?.data?.data ?? {})
    rules.value = Array.isArray(data.rules) ? (data.rules as AutomationRule[]) : []
    globalEnabled.value = typeof data.enabled === 'boolean' ? data.enabled : true
  } catch (error) {
    loadError.value = describeError(error)
  } finally {
    loading.value = false
  }
}

async function toggleGlobal(): Promise<void> {
  if (globalSwitching.value || loading.value) return
  const target = !globalEnabled.value
  globalSwitchError.value = ''
  globalSwitching.value = true
  try {
    await approvalTaskService.setAutomationEnabled(target)
    globalEnabled.value = target
    toast.success(target ? '全局自动化已开启' : '全局自动化已关闭')
    await load()
  } catch (error) {
    globalSwitchError.value = describeError(error)
    toast.error(describeError(error))
  } finally {
    globalSwitching.value = false
  }
}
const formOpen = ref(false)
const editingId = ref<number | null>(null)
const saving = ref(false)
const formError = ref('')
const form = reactive({
  name: '',
  eventType: 'task_completed',
  actionType: 'webhook' as 'webhook' | 'message',
  url: '',
  title: '',
  body: '',
  enabled: true,
})
const editing = computed(() => editingId.value !== null)

function resetForm(): void {
  form.name = ''
  form.eventType = 'task_completed'
  form.actionType = 'webhook'
  form.url = ''
  form.title = ''
  form.body = ''
  form.enabled = true
  formError.value = ''
}

function openCreate(): void {
  editingId.value = null
  resetForm()
  formOpen.value = true
}

function openEdit(rule: AutomationRule): void {
  editingId.value = rule.id
  formError.value = ''
  form.name = rule.name
  form.eventType = rule.event
  form.actionType = rule.action === 'message' ? 'message' : 'webhook'
  form.url = String(rule.action_config?.url ?? '')
  form.title = String(rule.action_config?.title ?? '')
  form.body = String(rule.action_config?.body ?? '')
  form.enabled = rule.enabled
  formOpen.value = true
}

function closeForm(): void {
  if (saving.value) return
  formOpen.value = false
}

async function submitForm(): Promise<void> {
  if (saving.value) return
  formError.value = ''
  saving.value = true
  try {
    if (editingId.value === null) {
      await approvalTaskService.createAutomationRule({
        name: form.name,
        event_type: form.eventType,
        action_type: form.actionType,
        action_config: form.actionType === 'webhook' ? { url: form.url } : { title: form.title, body: form.body },
      })
      toast.success('规则已创建')
    } else {
      await approvalTaskService.updateAutomationRule(editingId.value, { enabled: form.enabled })
      toast.success('规则已更新')
    }
    formOpen.value = false
    await load()
  } catch (error) {
    // 后端 400 消息以字段名开头（name: / action_config.url: …），原文透传给管理员。
    formError.value = describeError(error)
  } finally {
    saving.value = false
  }
}

const deleteTarget = ref<AutomationRule | null>(null)
const deleting = ref(false)

function askDelete(rule: AutomationRule): void {
  deleteTarget.value = rule
}

function cancelDelete(): void {
  if (deleting.value) return
  deleteTarget.value = null
}

async function doDelete(): Promise<void> {
  const target = deleteTarget.value
  if (!target || deleting.value) return
  deleting.value = true
  try {
    await approvalTaskService.deleteAutomationRule(target.id)
    toast.success('规则已删除')
    deleteTarget.value = null
    await load()
  } catch (error) {
    toast.error(describeError(error))
  } finally {
    deleting.value = false
  }
}

function describeAction(rule: AutomationRule): string {
  if (rule.action === 'webhook') return `webhook → ${String(rule.action_config?.url ?? '—')}`
  return `message：${String(rule.action_config?.title ?? '（无标题）')}`
}

onMounted(load)
</script>

<style scoped>
.automation-rules{display:flex;flex-direction:column;gap:var(--space-4)}
.ar-toolbar{display:flex;align-items:center;gap:var(--space-3);flex-wrap:wrap}
.ar-global{display:flex;align-items:center;gap:var(--space-2);flex-wrap:wrap;margin-top:var(--space-2)}
.ar-global-label{font-size:var(--font-size-sm);color:var(--ink-secondary)}
.ar-global-hint{font-size:var(--font-size-xs);color:var(--ink-muted)}
.ar-form{display:flex;flex-direction:column;gap:var(--space-2);padding:var(--space-4)}
.ar-form-title{margin:0 0 var(--space-2);font-size:var(--font-size-md)}
.ar-field{font-size:var(--font-size-sm);color:var(--ink-secondary);margin-top:var(--space-2)}
.ar-enabled{display:flex;align-items:center;gap:var(--space-2);margin-top:var(--space-2);font-size:var(--font-size-base)}
.ar-hint{margin:0;font-size:var(--font-size-xs);color:var(--ink-muted)}
.ar-form-actions{display:flex;gap:var(--space-2);margin-top:var(--space-3)}
.error-msg{color:var(--color-error);margin:0}
</style>
