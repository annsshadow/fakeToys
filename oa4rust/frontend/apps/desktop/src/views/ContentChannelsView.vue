<template>
  <div class="content-channels page-shell" data-testid="content-channels-view">
    <PageHeader title="内容中心 · 栏目" subtitle="按栏目浏览内容中心的内容组织；下方可新建、修改、删除栏目，写操作需二次确认。" />
    <section class="o2-card overview-section" role="region" aria-label="栏目概览">
      <div class="o2-panel-head">
        <h2>栏目概览</h2>
        <span class="o2-panel-head__meta">可维护</span>
      </div>
      <dl class="o2-kv">
        <dt>栏目总数</dt><dd>{{ rows.length }}</dd>
        <dt>数据源</dt><dd>内容中心栏目列表接口</dd>
        <dt>字段口径</dt><dd>按后端真实字段展示，缺省值以破折号占位；写操作落库后按服务器权威态刷新。</dd>
      </dl>
      <div class="cc-maintenance" data-testid="content-channel-maintenance">
        <h3 class="cc-write-title">栏目维护</h3>
        <div class="cc-write-form">
          <label class="cc-field"><span>栏目名称</span><input v-model="draft.name" aria-label="栏目名称" placeholder="必填" /></label>
          <label class="cc-field"><span>上级栏目 ID</span><input v-model="draft.parentId" aria-label="上级栏目 ID" placeholder="可选" /></label>
          <label class="cc-field"><span>排序</span><input v-model="draft.sortOrder" type="number" aria-label="排序" placeholder="可选" /></label>
          <label class="cc-field"><span>描述</span><input v-model="draft.description" aria-label="描述" placeholder="可选" /></label>
        </div>
        <div class="cc-write-actions">
          <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="busy || forbidden" @click="askCreate">新建栏目</button>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy || forbidden || !editingId" @click="askUpdate">保存修改</button>
          <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :disabled="busy || forbidden || !editingId" @click="askDelete">删除栏目</button>
        </div>
        <p class="cc-write-hint">在列表行点「编辑」可带入该栏目；所有写操作都会先弹出确认框。</p>
        <p v-if="writeError" class="cc-write-error" role="alert">{{ writeError }}</p>
        <p v-if="writeNotice" class="cc-write-notice" role="status">{{ writeNotice }}</p>
        <ConfirmDialog
          :open="confirm.open"
          :title="confirm.title"
          :message="confirm.message"
          :confirm-text="confirm.confirmText"
          :tone="confirm.tone"
          :busy="busy"
          @confirm="runWrite"
          @cancel="cancelWrite"
        />
      </div>
    </section>
    <section class="o2-card list-section" role="region" aria-label="栏目列表">
      <div class="o2-panel-head">
        <h2>栏目列表</h2>
        <span class="o2-panel-head__meta">共 {{ rows.length }} 条</span>
      </div>
      <p v-if="query.isLoading.value" role="status" class="cc-state">加载中...</p>
      <div v-else-if="loadError" role="alert" class="cc-state cc-error"><span>{{ loadError }}</span><button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reload">重试</button></div>
      <p v-else-if="!rows.length" role="status" class="cc-state">暂无栏目</p>
      <DataTable
        v-else
        :columns="columns"
        :rows="tableRows"
        :row-key="(row) => String(row.id ?? row.name ?? '')"
        :table-attrs="{ class: 'cc-table' }"
        :row-attrs="() => ({ 'data-testid': 'content-channel-row' })"
      >
        <template #cell-name="{ row }"><span class="o2-cell-strong">{{ row.name ?? '—' }}</span></template>
        <template #cell-parentId="{ row }">{{ row.parentId ?? '—' }}</template>
        <template #cell-sortOrder="{ row }">{{ row.sortOrder ?? '—' }}</template>
        <template #cell-status="{ row }"><StatusTag :status="String(row.status ?? '')" :label-map="STATUS_LABELS" :tone-map="STATUS_TONES" /></template>
        <template #cell-description="{ row }">{{ row.description ?? '—' }}</template>
        <template #cell-updateTime="{ row }">{{ formatBusinessDateTime(String(row.updateTime ?? '—')) }}</template>
        <template #actions="{ row }">
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="editTableRow(row)">编辑</button>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="!row.id" @click="deleteTableRow(row)">删除</button>
        </template>
      </DataTable>
    </section>
    <section class="o2-card back-section" role="region" aria-label="返回内容中心">
      <h2 class="cc-back-title">返回内容中心</h2>
      <router-link class="o2-btn o2-btn--ghost o2-btn--sm" to="/content/documents">前往内容中心 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
    </section>
  </div>
</template>
<script setup lang="ts">
import { columnAdminService, contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { ConfirmDialog, DataTable, PageHeader, StatusTag } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { describeFailure } from './envelopeGuard'
import { describeListError } from './listQuery'
import { formatBusinessDateTime } from '../utils/date'
interface ChannelRow { id?: string; name?: string; parentId?: string; sortOrder?: number; description?: string; status?: string; createTime?: string; updateTime?: string }
const STATUS_LABELS: Record<string, string> = { active: '启用', inactive: '停用', draft: '草稿', published: '已发布', disabled: '已停用', '': '未知' }
const STATUS_TONES: Record<string, string> = { active: 'success', inactive: 'neutral', draft: 'neutral', published: 'success', disabled: 'danger' }
const query = useQuery({ queryKey: ['r31', 'content', 'channels'], queryFn: async () => { const response: any = await contentCenterService.listColumns(); const list = response?.data?.data ?? response?.data ?? []; return (Array.isArray(list) ? list : []) as ChannelRow[] }, staleTime: 30_000 })
const rows = computed<ChannelRow[]>(() => query.data.value ?? [])
const columns: TableColumn[] = [
  { key: 'name', label: '名称' },
  { key: 'parentId', label: '上级' },
  { key: 'sortOrder', label: '排序', align: 'right' },
  { key: 'status', label: '状态' },
  { key: 'description', label: '描述' },
  { key: 'updateTime', label: '更新' },
]
const tableRows = computed<Record<string, unknown>[]>(() => rows.value as unknown as Record<string, unknown>[])
function editTableRow(row: Record<string, unknown>): void { editRow(row as unknown as ChannelRow) }
function deleteTableRow(row: Record<string, unknown>): void { askDeleteRow(row as unknown as ChannelRow) }
const loadError = computed(() => { const e = query.error.value; return e ? describeListError('栏目列表加载失败', e) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r31', 'content', 'channels'] }) }
// ── 栏目维护：写操作统一走 columnAdminService，二次确认 + 失败原文 + 成功刷新 ──
type WriteKind = 'create' | 'update' | 'delete'
interface Draft { name: string; parentId: string; sortOrder: string; description: string }
const emptyDraft = (): Draft => ({ name: '', parentId: '', sortOrder: '', description: '' })
const draft = ref<Draft>(emptyDraft())
const editingId = ref('')
const busy = ref(false)
const forbidden = ref(false)
function isForbiddenError(error: unknown): boolean {
  const message = error instanceof Error ? error.message : ''
  return /403|forbidden|无权限|权限不足/i.test(message)
}
const writeError = ref('')
const writeNotice = ref('')
const confirm = ref({ open: false, kind: 'create' as WriteKind, title: '', message: '', confirmText: '确认', tone: 'primary' as 'primary' | 'danger' })
function draftBody(): Record<string, unknown> {
  const body: Record<string, unknown> = { name: draft.value.name.trim() }
  if (draft.value.parentId.trim()) body.parentId = draft.value.parentId.trim()
  if (draft.value.sortOrder !== '') body.sortOrder = Number(draft.value.sortOrder)
  if (draft.value.description.trim()) body.description = draft.value.description.trim()
  return body
}
function openConfirm(kind: WriteKind, title: string, message: string, confirmText: string, tone: 'primary' | 'danger'): void {
  confirm.value = { open: true, kind, title, message, confirmText, tone }
}
function resetWriteState(): void { writeError.value = ''; writeNotice.value = '' }
function askCreate(): void {
  resetWriteState()
  if (!draft.value.name.trim()) { writeError.value = '请先填写栏目名称'; return }
  openConfirm('create', '新建栏目', '确认新建栏目「' + draft.value.name.trim() + '」？', '确认新建', 'primary')
}
function editRow(row: ChannelRow): void {
  editingId.value = String(row.id ?? '')
  draft.value = { name: String(row.name ?? ''), parentId: String(row.parentId ?? ''), sortOrder: row.sortOrder == null ? '' : String(row.sortOrder), description: String(row.description ?? '') }
  resetWriteState()
  writeNotice.value = editingId.value ? '已带入栏目「' + draft.value.name + '」' : '该行没有栏目 ID，无法修改'
}
function askUpdate(): void {
  resetWriteState()
  if (!editingId.value) { writeError.value = '请先在列表行点「编辑」选择栏目'; return }
  if (!draft.value.name.trim()) { writeError.value = '请先填写栏目名称'; return }
  openConfirm('update', '保存栏目修改', '确认用当前表单内容更新栏目「' + draft.value.name.trim() + '」？', '确认保存', 'primary')
}
function askDelete(): void {
  resetWriteState()
  if (!editingId.value) { writeError.value = '请先在列表行点「编辑」选择栏目'; return }
  openConfirm('delete', '删除栏目', '确认删除栏目「' + (draft.value.name || editingId.value) + '」？删除后列表将不再显示。', '确认删除', 'danger')
}
function askDeleteRow(row: ChannelRow): void {
  editRow(row)
  if (editingId.value) askDelete()
}
function cancelWrite(): void { if (!busy.value) confirm.value = { ...confirm.value, open: false } }
async function runWrite(): Promise<void> {
  if (busy.value) return
  const kind = confirm.value.kind
  busy.value = true
  writeError.value = ''
  writeNotice.value = ''
  try {
    if (kind === 'create') await columnAdminService.createColumn(draftBody())
    else if (kind === 'update') await columnAdminService.updateColumn(editingId.value, draftBody())
    else await columnAdminService.deleteColumn(editingId.value)
    writeNotice.value = kind === 'create' ? '栏目已创建' : kind === 'update' ? '栏目已更新' : '栏目已删除'
    confirm.value = { ...confirm.value, open: false }
    if (kind === 'delete') { editingId.value = ''; draft.value = emptyDraft() }
    await qc.invalidateQueries({ queryKey: ['r31', 'content', 'channels'] })
  } catch (error) {
    if (isForbiddenError(error)) forbidden.value = true
    writeError.value = describeFailure('栏目写入失败', error)
  } finally {
    busy.value = false
  }
}
</script>
<style scoped>
/* 宽度与内边距交给全局 .page-shell（与 ContentDocumentsView 同一策略），这里只管本页节奏。 */
.overview-section, .list-section { margin-bottom: var(--space-4); }
.back-section { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--space-3); }
.cc-back-title { margin: 0; font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); color: var(--ink-secondary); }
.cc-state { margin: 0; padding: var(--space-3); color: var(--ink-secondary); }
.cc-error { display: flex; flex-wrap: wrap; gap: var(--space-3); align-items: center; color: var(--color-error); }
.cc-maintenance { display: flex; flex-direction: column; gap: var(--space-3); margin-top: var(--space-4); padding-top: var(--space-4); border-top: 1px solid var(--hairline); }
.cc-write-title { margin: 0; font-size: var(--font-size-sm); color: var(--ink); }
.cc-write-form { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: var(--space-2); }
.cc-field { display: flex; flex-direction: column; gap: 4px; font-size: var(--font-size-xs); color: var(--ink-secondary); }
.cc-field input { box-sizing: border-box; width: 100%; padding: 6px 8px; border: 1px solid var(--hairline); border-radius: var(--radius-sm); background: var(--surface-2); color: var(--ink); }
.cc-write-actions { display: flex; flex-wrap: wrap; gap: var(--space-2); }
.cc-write-hint { margin: 0; font-size: var(--font-size-xs); color: var(--ink-muted); }
.cc-write-error { margin: 0; color: var(--color-error); }
.cc-write-notice { margin: 0; color: var(--ink-secondary); }
.cc-row-actions { display: flex; gap: var(--space-1); }
</style>
