<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, StatusTag, Pagination, ConfirmDialog, DataTable } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { describeFailure, requireSuccess } from './envelopeGuard'
import { formatBusinessDateTime } from '../utils/date'
import { clampPage } from '../utils/paging'
import { unwrapPage } from '../utils/pageEnvelope'

/**
 * 内容中心 · 文档页：列表/详情全部走 document 域真实读写端点，
 * 分页与 keyword 交给服务端（total 取后端独立 COUNT），页面不做本地切片/过滤。
 */
const qc = useQueryClient()
const page = ref(1)
const pageSize = ref(20)
const keyword = ref('')
const appliedKeyword = ref('')
const statusFilter = ref('all')

const listQuery = useQuery({
  queryKey: computed(() => ['r7', 'content', 'documents', page.value, pageSize.value, appliedKeyword.value, statusFilter.value]),
  queryFn: async () =>
    requireSuccess(
      await contentCenterService.listMyDocuments({
        page: page.value,
        size: pageSize.value,
        keyword: appliedKeyword.value || undefined,
        status: statusFilter.value === 'all' ? undefined : statusFilter.value,
      }),
    ),
})
const rows = computed(() => unwrapPage<Record<string, unknown>>(listQuery.data.value).rows)
// 分页器的 total 必须是后端显式 count（独立 COUNT(*)），不能用本地数组长度；缺失时为 null。
const total = computed<number | null>(() => unwrapPage(listQuery.data.value).total)
const columns: TableColumn[] = [
  { key: 'title', label: '标题' },
  { key: 'category', label: '栏目' },
  { key: 'creator', label: '提交人' },
  { key: 'createTime', label: '创建时间' },
  { key: 'status', label: '状态' },
]
function documentRowKey(row: Record<string, unknown>, index: number): string {
  return String(row.id ?? index)
}
function documentRowAttrs(): Record<string, string> {
  return { 'data-testid': 'content-document-row' }
}
// 删除末条/筛选后服务端 count 缩小，页码不得停留在越界空页（t988）。复用 clampPage 保持幂等。
watch(total, (n) => {
  if (n === null) return
  const lastPage = Math.max(1, Math.ceil(n / pageSize.value))
  const safe = clampPage(page.value, lastPage)
  if (safe !== page.value) page.value = safe
})
const loadError = computed(() => { const e: any = listQuery.error.value; return e instanceof Error ? e.message : '' })

// 栏目下拉选项：与栏目页同一读端，但通过独立门面方法，避免改动被 R31 锁定的 listColumns。
const columnOptionsQuery = useQuery({
  queryKey: ['r7', 'content', 'column-options'],
  queryFn: async () => requireSuccess(await contentCenterService.listColumnOptions()),
})
function asColumnOptions(value: unknown): Array<{ id: string; name: string }> {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list)
    ? list.map((c: any) => ({ id: String(c?.id ?? ''), name: String(c?.name ?? '') })).filter((c) => !!c.id)
    : []
}
const columnOptions = computed(() => asColumnOptions(columnOptionsQuery.data.value))
const columnOptionsFailed = computed(() => columnOptionsQuery.isError.value)

const selectedDocument = ref<Record<string, unknown> | null>(null)
const selectedId = computed(() => String(selectedDocument.value?.id ?? ''))
const detailQuery = useQuery({
  queryKey: computed(() => ['r7', 'content', 'document', selectedId.value]),
  enabled: computed(() => !!selectedId.value),
  // 详情接口返回 ActionResult 信封（data 内才是文档），必须解包后再给计算属性；
  // requireSuccess 仍负责把 type=error 抛出来。与 ContentDetailView.vue 的详情读取同口径。
  queryFn: async () => {
    const response: any = requireSuccess(await contentCenterService.getDocumentDetail(selectedId.value))
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})
// 详情接口为真值来源：列表行仅用于选中态，不覆盖详情字段。
const documentDetail = computed<Record<string, unknown>>(() => {
  const raw = (detailQuery.data.value ?? selectedDocument.value ?? {}) as Record<string, unknown>
  return { ...raw, categoryId: String(raw.categoryId ?? raw.category_id ?? ''), categoryName: String(raw.category_name ?? raw.categoryName ?? '') }
})
function selectDocument(row: Record<string, unknown>): void {
  selectedDocument.value = row
  writeError.value = ''
  writeNotice.value = ''
}
function closeDocument(): void { selectedDocument.value = null }

const STATUS_LABELS: Record<string, string> = { draft: '草稿', published: '已发布' }
function statusOf(row: Record<string, unknown>): string { return String(row.status ?? '') }
function canEdit(row: Record<string, unknown>): boolean { return statusOf(row) === 'draft' }
function canPublish(row: Record<string, unknown>): boolean { return statusOf(row) === 'draft' }
function canCancel(row: Record<string, unknown>): boolean { return statusOf(row) === 'published' }
function canDelete(row: Record<string, unknown>): boolean { return statusOf(row) === 'draft' }

function reload(): void { void qc.invalidateQueries({ queryKey: ['r7', 'content'] }) }
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
function clearKeyword(): void { keyword.value = ''; appliedKeyword.value = ''; page.value = 1 }
function onStatusChange(): void { page.value = 1 }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }

// ── 写入口：新建 / 编辑 / 发布 / 撤回 / 删除 ──────────────────────────
type WriteKind = 'create' | 'update' | 'publish' | 'cancelPublish' | 'delete'
const editorOpen = ref(false)
const editingId = ref('')
const formTitle = ref('')
const formCategory = ref('')
const formContent = ref('')
const formError = ref('')
// 编辑详情：列表不投影正文，必须按 id 拉详情；未取到详情前禁止保存，避免空正文覆盖库中内容。
const editDetailLoading = ref(false)
const editDetailError = ref('')
const editDetailReady = ref(true)
const editFormBlocked = computed(() => !!editingId.value && (editDetailLoading.value || !editDetailReady.value || !!editDetailError.value))
// 编辑回填的栏目可能已被删除：保留原值提交，并在选择器上给出提示。
const categoryMissing = computed(() => !!formCategory.value && !columnOptions.value.some((c) => c.id === formCategory.value))

function openCreate(): void {
  editingId.value = ''
  formTitle.value = ''
  formCategory.value = ''
  formContent.value = ''
  formError.value = ''
  editDetailLoading.value = false
  editDetailError.value = ''
  editDetailReady.value = true
  editorOpen.value = true
}
function openEdit(row: Record<string, unknown>): void {
  editingId.value = String(row.id ?? '')
  // 列表行先回填它确实拥有的字段，避免抽屉空白闪烁；正文等详情返回。
  formTitle.value = String(row.title ?? '')
  formCategory.value = String(row.category_id ?? row.categoryId ?? '')
  formContent.value = ''
  formError.value = ''
  editDetailError.value = ''
  editDetailReady.value = false
  editorOpen.value = true
  void loadEditDetail(editingId.value)
}
// 详情是正文的唯一来源：列表端点不投影 content，直接用行数据会把空串写回库。
async function loadEditDetail(id: string): Promise<void> {
  if (!id) { editDetailReady.value = true; return }
  editDetailLoading.value = true
  try {
    const response: any = requireSuccess(await contentCenterService.getDocumentDetail(id))
    const detail = (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
    if (editingId.value !== id) return // 期间已切换编辑对象：丢弃过期结果
    formTitle.value = String(detail.title ?? formTitle.value)
    formCategory.value = String(detail.category_id ?? detail.categoryId ?? formCategory.value)
    formContent.value = String(detail.content ?? '')
    editDetailReady.value = true
  } catch (error) {
    editDetailError.value = describeFailure('加载文档详情失败', error)
  } finally {
    editDetailLoading.value = false
  }
}
function closeEditor(): void { if (busyKey.value) return; editorOpen.value = false }

const confirmOpen = ref(false)
const pendingWrite = ref<{ kind: WriteKind; id: string; title: string } | null>(null)
const busyKey = ref('')
const writeError = ref('')
const writeNotice = ref('')

function validateForm(): boolean {
  if (!formTitle.value.trim()) { formError.value = '标题必填'; return false }
  formError.value = ''
  return true
}
function requestCreate(): void {
  if (!validateForm()) return
  pendingWrite.value = { kind: 'create', id: '', title: formTitle.value.trim() }
  confirmOpen.value = true
}
function requestUpdate(): void {
  if (editFormBlocked.value) {
    formError.value = editDetailError.value || (editDetailLoading.value ? '正在加载文档详情，请稍候再保存' : '正文尚未取到，暂不能保存')
    return
  }
  if (!validateForm()) return
  pendingWrite.value = { kind: 'update', id: editingId.value, title: formTitle.value.trim() }
  confirmOpen.value = true
}
function requestRow(kind: WriteKind, row: Record<string, unknown>): void {
  pendingWrite.value = { kind, id: String(row.id ?? ''), title: String(row.title ?? row.id ?? '') }
  confirmOpen.value = true
}
const WRITE_LABELS: Record<WriteKind, string> = {
  create: '新建文档',
  update: '保存文档修改',
  publish: '发布文档',
  cancelPublish: '撤回文档',
  delete: '删除文档',
}
function confirmText(): string {
  const pending = pendingWrite.value
  if (!pending) return ''
  const target = pending.title || pending.id
  const tail = pending.kind === 'delete'
    ? '删除后列表不再显示，且不可在本页恢复。'
    : pending.kind === 'publish'
      ? '发布后状态变为已发布。'
      : pending.kind === 'cancelPublish' ? '撤回后回到草稿状态。' : ''
  return '确认' + WRITE_LABELS[pending.kind] + '「' + target + '」？' + tail
}
function cancelWrite(): void { confirmOpen.value = false; pendingWrite.value = null }
function writeFailure(kind: WriteKind, error: unknown): string {
  const base = describeFailure(WRITE_LABELS[kind] + '失败', error)
  const payload = (error as { payload?: unknown })?.payload
  if (payload && typeof payload === 'object') {
    const p = payload as Record<string, unknown>
    const raw = String(p.message ?? p.prompt ?? '')
    if (raw && !base.includes(raw)) return base + '（服务端原文：' + raw + '）'
  }
  return base
}
async function confirmWrite(): Promise<void> {
  const pending = pendingWrite.value
  confirmOpen.value = false
  pendingWrite.value = null
  if (!pending || busyKey.value) return
  busyKey.value = pending.kind + ':' + pending.id
  writeError.value = ''
  writeNotice.value = ''
  try {
    if (pending.kind === 'create') {
      const created: any = requireSuccess(
        await contentCenterService.createDocument({
          title: formTitle.value.trim(),
          categoryId: formCategory.value.trim(),
          content: formContent.value,
        }),
      )
      const newId = String(created?.data?.id ?? '')
      editorOpen.value = false
      writeNotice.value = '文档已新建' + (newId ? '（' + newId + '）' : '')
      page.value = 1
      await qc.invalidateQueries({ queryKey: ['r7', 'content'] })
      if (newId) selectedDocument.value = { id: newId, title: formTitle.value.trim(), status: 'draft' }
    } else if (pending.kind === 'update') {
      if (editFormBlocked.value) {
        writeError.value = editDetailError.value || '正文尚未取到，不能保存'
        return
      }
      requireSuccess(
        await contentCenterService.updateDocument(pending.id, {
          title: formTitle.value.trim(),
          categoryId: formCategory.value.trim(),
          content: formContent.value,
        }),
      )
      editorOpen.value = false
      writeNotice.value = '文档修改已保存'
      await qc.invalidateQueries({ queryKey: ['r7', 'content'] })
    } else if (pending.kind === 'publish') {
      requireSuccess(await contentCenterService.publishDocument(pending.id))
      writeNotice.value = '文档已发布'
      await qc.invalidateQueries({ queryKey: ['r7', 'content'] })
    } else if (pending.kind === 'cancelPublish') {
      requireSuccess(await contentCenterService.cancelPublishDocument(pending.id))
      writeNotice.value = '文档已撤回为草稿'
      await qc.invalidateQueries({ queryKey: ['r7', 'content'] })
    } else {
      requireSuccess(await contentCenterService.deleteDocument(pending.id))
      writeNotice.value = '文档已删除'
      if (selectedId.value === pending.id) selectedDocument.value = null
      await qc.invalidateQueries({ queryKey: ['r7', 'content'] })
    }
  } catch (error) {
    writeError.value = writeFailure(pending.kind, error)
  } finally {
    busyKey.value = ''
  }
}
</script>

<template>
  <div class="page-shell content-documents" data-testid="content-documents-view">
    <PageHeader title="内容中心 · 文档" subtitle="文档清单支持服务端分页与检索；新建 / 编辑 / 发布 / 撤回 / 删除都在本页闭环" />
    <NoticeBar tone="info" text="列表与详情字段缺失时显示「—」；写操作失败会如实显示服务端原因，成功后会刷新列表。" />
    <p v-if="writeNotice" class="state success-state" role="status" data-testid="content-write-notice">{{ writeNotice }}</p>
    <p v-if="writeError" class="state error-state" role="alert" data-testid="content-write-error">{{ writeError }}</p>
    <AsyncState :loading="listQuery.isLoading.value" :error="loadError" @retry="reload">
      <section class="o2-card list-panel" data-testid="content-document-list">
        <div class="o2-panel-head">
          <h2>文档清单</h2>
          <span class="o2-panel-head__meta">共 {{ total }} 篇</span>
          <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" data-testid="content-create-document" @click="openCreate">新建文档</button>
        </div>
        <form class="o2-searchbar" @submit.prevent="onSearch">
          <span class="o2-searchbar__field">
            <label class="o2-searchbar__label" for="doc-q">搜索标题</label>
            <input id="doc-q" v-model="keyword" class="o2-input" aria-label="搜索文档标题" placeholder="搜索文档标题（服务端过滤）" />
          </span>
          <span class="o2-searchbar__field o2-searchbar__field--compact">
            <label class="o2-searchbar__label" for="doc-status">状态</label>
            <select id="doc-status" v-model="statusFilter" class="o2-input" aria-label="按状态筛选" @change="onStatusChange">
              <option value="all">全部状态</option>
              <option value="draft">草稿</option>
              <option value="published">已发布</option>
            </select>
          </span>
          <span class="o2-searchbar__actions">
            <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
            <button v-if="appliedKeyword" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearKeyword">清除筛选</button>
          </span>
        </form>
        <EmptyState v-if="rows.length === 0" title="暂无文档" description="当前条件下没有可见文档" />
        <DataTable
          v-else
          :columns="columns"
          :rows="rows"
          :row-key="documentRowKey"
          :selected-key="selectedId"
          :row-attrs="documentRowAttrs"
          @row-click="selectDocument"
        >
          <template #cell-title="{ row: d }"><span class="o2-cell-strong">{{ String(d.title ?? '').trim() ? String(d.title) : '未命名文档' }}</span></template>
          <template #cell-category="{ row: d }">{{ String(d.category_name ?? d.categoryName ?? '') || '—' }}</template>
          <template #cell-creator="{ row: d }">{{ String(d.creator ?? '—') }}</template>
          <template #cell-createTime="{ row: d }">{{ formatBusinessDateTime(d.create_time ?? d.createTime ?? '—') }}</template>
          <template #cell-status="{ row: d }"><StatusTag :status="String(d.status ?? '')" :label-map="STATUS_LABELS" /></template>
          <template #actions="{ row: d }">
            <button v-if="canEdit(d)" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="!!busyKey" @click.stop="openEdit(d)">编辑</button>
            <button v-if="canPublish(d)" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="!!busyKey" @click.stop="requestRow('publish', d)">发布</button>
            <button v-if="canCancel(d)" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="!!busyKey" @click.stop="requestRow('cancelPublish', d)">撤回</button>
            <button v-if="canDelete(d)" type="button" class="o2-btn o2-btn--danger o2-btn--sm" :disabled="!!busyKey" @click.stop="requestRow('delete', d)">删除</button>
          </template>
        </DataTable>
        <Pagination :page="page" :page-size="pageSize" :total="total" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </section>
      <div v-if="selectedDocument" class="o2-drawer-backdrop" @click="closeDocument"></div>
      <section v-if="selectedDocument" class="o2-card o2-drawer-panel detail-panel" data-testid="content-document-detail" role="dialog" aria-label="文档详情">
        <button type="button" class="o2-drawer-close" aria-label="关闭文档详情" @click="closeDocument">×</button>
        <div class="o2-panel-head">
          <h2>文档详情</h2>
          <span class="o2-panel-head__meta">{{ selectedId }}</span>
        </div>
        <p v-if="detailQuery.isLoading.value" class="state" role="status">加载中...</p>
        <p v-else-if="detailQuery.isError.value" class="state error-state" role="alert">{{ detailQuery.error.value?.message ?? '详情加载失败，请重试' }}</p>
        <dl v-else class="kv o2-kv">
          <dt>标题</dt><dd>{{ String(documentDetail.title ?? '—') }}</dd>
          <dt>栏目</dt><dd :data-category-id="String(documentDetail.categoryId ?? '')">{{ String(documentDetail.categoryName ?? '') || '—' }}</dd>
          <dt>提交人</dt><dd>{{ String(documentDetail.creator ?? '—') }}</dd>
          <dt>创建时间</dt><dd>{{ formatBusinessDateTime(documentDetail.create_time ?? documentDetail.createTime ?? '—') }}</dd>
          <dt>状态</dt><dd><StatusTag :status="String(documentDetail.status ?? '')" :label-map="STATUS_LABELS" /></dd>
        </dl>
      </section>
    </AsyncState>
    <div v-if="editorOpen" class="o2-drawer-backdrop" @click="closeEditor"></div>
    <section v-if="editorOpen" class="o2-card o2-drawer-panel editor-panel" data-testid="content-document-editor" role="dialog" aria-label="文档编辑">
      <button type="button" class="o2-drawer-close" aria-label="关闭文档编辑" @click="closeEditor">×</button>
      <div class="o2-panel-head">
        <h2>{{ editingId ? '编辑文档' : '新建文档' }}</h2>
        <span class="o2-panel-head__meta">{{ editingId || '新建' }}</span>
      </div>
      <div class="editor-form">
        <label class="field-label" for="doc-title">标题（必填）</label>
        <input id="doc-title" v-model="formTitle" class="o2-input" aria-label="文档标题" placeholder="请输入文档标题" />
        <label class="field-label" for="doc-category">栏目（可选）</label>
        <select v-if="!columnOptionsFailed" id="doc-category" v-model="formCategory" class="o2-input" aria-label="所属栏目">
          <option value="">不指定栏目</option>
          <option v-for="c in columnOptions" :key="c.id" :value="c.id">{{ c.name || c.id }}</option>
          <option v-if="categoryMissing" :value="formCategory">原栏目已不存在（保留原值）</option>
        </select>
        <template v-else>
          <input id="doc-category" v-model="formCategory" class="o2-input" aria-label="栏目 ID" placeholder="请输入栏目 ID" />
          <p class="field-hint" role="status">栏目列表加载失败，暂用手动填写栏目 ID；保存时仍按所填值提交。</p>
        </template>
        <p v-if="categoryMissing && !columnOptionsFailed" class="field-hint" role="status">原栏目已不存在：可重新选择，或保留原值继续保存。</p>
        <label class="field-label" for="doc-content">正文</label>
        <textarea id="doc-content" v-model="formContent" class="o2-input" rows="6" aria-label="文档正文" placeholder="请输入正文内容" :disabled="!!editingId && editDetailLoading"></textarea>
      </div>
      <p v-if="editingId && editDetailLoading" class="state" role="status" data-testid="edit-detail-loading">正在加载文档详情（正文以服务端为准）…</p>
      <p v-else-if="editingId && editDetailError" class="state error-state" role="alert" data-testid="edit-detail-error">{{ editDetailError }}</p>
      <p v-if="formError" class="state error-state" role="alert">{{ formError }}</p>
      <div class="action-buttons">
        <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="!!busyKey || editFormBlocked" @click="editingId ? requestUpdate() : requestCreate()">{{ editingId ? '保存修改' : '创建文档' }}</button>
        <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="!!busyKey" @click="closeEditor">取消</button>
      </div>
    </section>
    <ConfirmDialog
      :open="confirmOpen"
      title="确认文档操作"
      :message="confirmText()"
      confirm-text="确认执行"
      :busy="!!busyKey"
      :tone="pendingWrite?.kind === 'delete' ? 'danger' : 'primary'"
      @confirm="confirmWrite"
      @cancel="cancelWrite"
    />
  </div>
</template>
<style scoped>
/* 布局胶水；检索条 / 表格 / 抽屉头一律消费 o2-design.css 共享原语。 */
.list-panel { margin-bottom: var(--space-3); }
:deep(.o2-table tbody tr) { cursor: pointer; }
:deep(.o2-table tbody tr.is-selected) { box-shadow: inset 3px 0 0 var(--brand); }
.error-state { color: var(--color-error); }
.success-state { color: var(--color-success); }
.editor-form { display: flex; flex-direction: column; gap: var(--space-2); }
.field-label { color: var(--ink-muted); font-size: var(--font-size-sm); }
.action-buttons { display: flex; gap: var(--space-2); margin-top: var(--space-3); }
.field-hint { color: var(--ink-muted); font-size: var(--font-size-sm); margin: 0; }
</style>
