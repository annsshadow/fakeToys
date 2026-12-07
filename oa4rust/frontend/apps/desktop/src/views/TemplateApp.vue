<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="crud-view modern-page ai-page-b5 ai-panel">
    <AdminPageHeader title="模板管理" subtitle="模板表单（x_cms_form_v2）" />
    <AdminToolbar
      v-model="search"
      search-placeholder="搜索应用 / 名称"
      create-label="+ 新建"
      @search="loadData"
      @refresh="loadData"
      @create="openCreate"
    >
      <template #filters>
        <button type="button" class="btn-refresh" @click="loadTplCategory">分类</button>
      </template>
    </AdminToolbar>
    <div class="content-panel glass-card">
      <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
      <div v-if="loading" class="loading-state"><div class="skel" v-for="i in 5" :key="i"></div></div>
      <ListLoadError v-else-if="items.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
      <div v-else-if="items.length === 0" class="empty-state"><div class="empty-icon">📐</div><p>暂无模板</p></div>
      <AdminTable v-else
        :columns="columns"
        :rows="filtered as any[]"
        :loading="loading"
        :error="loadError"
        empty-text="暂无模板"
        @retry="reload"
      >
        <template #cell-name="{ row }">{{ row.name||'—' }}</template>
        <template #cell-app_id="{ row }">{{ row.app_id||'—' }}</template>
        <template #cell-status="{ row }">{{ row.status||'draft' }}</template>
        <template #cell-definition="{ row }">{{ row.definition||'—' }}</template>
        <template #cell-actions="{ row: item }">
          <button class="btn-sm" @click="viewDetail(item as any)">详情</button>
          <button class="btn-sm" @click="editItem(item as any)">编辑</button>
          <button class="btn-sm btn-del" :disabled="deletingId === item.id" @click="deleteItem(item as any)">删除</button>
        </template>
      </AdminTable>
    </div>
    <div v-if="detail.open" class="modal-overlay" @click.self="detail.open=false">
      <div class="modal glass-card">
        <h3>模板详情</h3>
        <div v-if="detail.loading" class="loading-state">加载中…</div>
        <template v-else>
          <div class="form-group"><label>名称</label><div class="detail-val">{{ detail.name||'—' }}</div></div>
          <div class="form-group"><label>应用 ID</label><div class="detail-val mono">{{ detail.appId||'—' }}</div></div>
          <div class="form-group"><label>状态</label><div class="detail-val mono">{{ detail.status||'—' }}</div></div>
          <div class="form-group"><label>创建者</label><div class="detail-val mono">{{ detail.creator||'—' }}</div></div>
          <div class="form-group"><label>定义（JSON）</label><div class="detail-val mono val-cell">{{ detail.definition||'—' }}</div></div>
        </template>
        <div class="modal-actions"><button class="btn-cancel" @click="detail.open=false">关闭</button></div>
      </div>
    </div>
    <div v-if="showCreate||showEdit" class="modal-overlay" @click.self="closeModal">
      <div class="modal glass-card">
        <h3>{{ showEdit?'编辑':'新建' }}模板</h3>
        <div class="form-group"><label>名称</label><input v-model="form.name" placeholder="模板名称" class="form-input" /></div>
        <div class="form-group"><label>应用 ID</label><input v-model="form.app_id" placeholder="app_id" class="form-input mono" /></div>
        <div class="form-group"><label>状态</label><input v-model="form.status" placeholder="draft / published" class="form-input mono" /></div>
        <div class="form-group"><label>定义（JSON）</label><textarea v-model="form.definition" rows="6" placeholder='{"moduleList":{...}}' class="form-textarea mono"></textarea></div>
        <div class="modal-actions">
          <button class="btn-cancel" @click="closeModal">取消</button>
          <button class="btn-save" :disabled="!form.name?.trim()||saving" @click="saveItem">{{ saving?'保存中…':'保存' }}</button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
const columns: AdminTableColumn[] = [
  { key: 'name', label: '名称' },
  { key: 'app_id', label: '应用' },
  { key: 'status', label: '状态' },
  { key: 'definition', label: '定义' },
  { key: 'actions', label: '操作' },
]

import { api } from '@oa4rust/sdk'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { AdminPageHeader, AdminTable, type AdminTableColumn, AdminToolbar } from '../components/admin/'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { liveQueryItems } from './liveQueryItems'
import { mutationErrorMessage } from './mutationError'

// 模板专用组件引用（避免 lint 误报未使用）
void AdminPageHeader
void AdminTable
void AdminToolbar

interface Item {
  id: string
  app_id?: string
  name?: string
  definition?: string
  status?: string
}

const listEp = '/api/templateform/list'
const tplCatText = ref('')
async function loadTplCategory() {
  try {
    // GET /api/templateform/list/category —— 模板表单分类
    const r: any = await api.get('/api/templateform/list/category')
    tplCatText.value = `模板分类：${Array.isArray(r?.data) ? r.data.length : 0}`
    toast.success(tplCatText.value)
  } catch (e: any) {
    toast.error(`加载分类失败: ${e?.message ?? ''}`)
  }
}
const createEp = '/api/templateform/create'
const qk = ['Template', 'list']

const search = ref(''),
  showCreate = ref(false),
  showEdit = ref(false),
  loading = ref(false),
  saving = ref(false)
const items = liveQueryItems<Item>(() => data.value),
  form = ref<Partial<Item>>({}),
  editingId = ref<string | null>(null)
const qc = useQueryClient()

const { data, isError, error } = useQuery({
  queryKey: qk,
  queryFn: async () => {
    loading.value = true
    try {
      const r = (await api.get(listEp)) as unknown as { data?: unknown }
      return Array.isArray(r?.data) ? (r.data as Item[]) : []
    } finally {
      loading.value = false
    }
  },
})
const { loadError, reload } = useListError({
  isError,
  error,
  queryKey: qk,
  label: '模板管理加载失败',
})

const filtered = computed(() =>
  search.value
    ? items.value.filter(
        (i) =>
          (i.name || '').toLowerCase().includes(search.value.toLowerCase()) ||
          (i.app_id || '').toLowerCase().includes(search.value.toLowerCase()),
      )
    : items.value,
)

function openCreate() {
  form.value = { name: '', app_id: '', status: 'draft', definition: '' }
  editingId.value = null
  showCreate.value = true
}
function editItem(item: Item) {
  form.value = { ...item }
  editingId.value = item.id
  showEdit.value = true
}
// 模板详情：GET /api/templateform/{id}（x_cms_form_v2 单行回读，distinct 于列表）
const detail = ref({ open: false, loading: false, name: '', appId: '', status: '', creator: '', definition: '' })
async function viewDetail(item: Item) {
  detail.value = { open: true, loading: true, name: '', appId: '', status: '', creator: '', definition: '' }
  try {
    const r: any = await api.get(`/api/templateform/${item.id}`)
    const d = r?.data ?? {}
    detail.value = {
      open: true,
      loading: false,
      name: String(d.name ?? item.name ?? ''),
      appId: String(d.appId ?? d.app_id ?? item.app_id ?? ''),
      status: String(d.status ?? ''),
      creator: String(d.creator ?? ''),
      definition: String(d.definition ?? ''),
    }
  } catch (e: any) {
    detail.value.loading = false
    toast.error(`加载详情失败: ${e?.message ?? ''}`)
  }
}
function closeModal() {
  showCreate.value = false
  showEdit.value = false
  form.value = {}
}
const saveM = useMutation({
  onError: (e) => toast.error(mutationErrorMessage(e)),
  mutationFn: async (payload: Item) => {
    if (editingId.value) return api.post(`/api/templateform/save/${editingId.value}`, payload)
    return api.post(createEp, payload)
  },
  onSuccess: () => {
    qc.invalidateQueries({ queryKey: qk })
    closeModal()
  },
  onSettled: () => (saving.value = false),
})
function saveItem() {
  if (saving.value) return
  saving.value = true
  saveM.mutate(form.value as Item)
}
const deletingId = ref('')
const delM = useMutation({
  onError: (e) => toast.error(mutationErrorMessage(e)),
  mutationFn: async (id: string) => api.post(`/api/templateform/delete/${id}`),
  onSuccess: () => {
    qc.invalidateQueries({ queryKey: qk })
  },
})
async function deleteItem(item: Item) {
  if (deletingId.value) return
  if (!(await confirmMsg('确定删除该模板？'))) return
  deletingId.value = item.id
  delM.mutate(item.id, { onSettled: () => (deletingId.value = '') })
}
function loadData() {
  reload()
}
// __TEMPLATE_IMPORT_REFS__
void AdminPageHeader
void AdminTable
void AdminToolbar
</script>
<style scoped>
.crud-view{display:flex;flex-direction:column;gap:16px;height:100%}
.view-header{display:flex;align-items:flex-start;justify-content:space-between;padding:16px 24px}
.view-header h1{font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:20px;color:var(--color-primary);margin:0 0 4px;text-shadow:0 0 15px var(--color-primary-glow)}
.subtitle{font-size:12px;color:var(--text-muted);margin:0}
.btn-primary{padding:8px 16px;border-radius:var(--radius-md);border:none;background:var(--color-primary);color:white;cursor:pointer;font-weight:600}
.content-panel{padding:16px}
.toolbar{display:flex;gap:8px;margin-bottom:16px}
.search-input{flex:1;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);outline:none}
.btn-refresh{padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);cursor:pointer}
.data-table{width:100%;border-collapse:collapse}
.data-table th,.data-table td{padding:10px 12px;text-align:left;border-bottom:1px solid var(--border-color)}
.data-table th{color:var(--text-muted);font-weight:600;font-size:12px;text-transform:uppercase}
.data-table tr:hover{background:var(--bg-hover)}
.val-cell{max-width:240px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.mono{font-family:'Fira Code',monospace;font-size:12px;color:var(--color-secondary)}
.btn-sm{padding:4px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);cursor:pointer;font-size:12px}
.btn-del{border-color:var(--color-danger);color:var(--color-danger)}.btn-del:disabled{opacity:.5;cursor:not-allowed}
.loading-state,.empty-state{padding:40px;text-align:center;color:var(--text-muted)}
.detail-val{padding:8px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);color:var(--text-primary);word-break:break-all}
.empty-icon{font-size:32px;margin-bottom:8px}
.modal-overlay{position:fixed;inset:0;background:var(--bg-overlay);display:flex;align-items:center;justify-content:center;z-index:100}
.modal{padding:24px;width:520px;max-width:90vw}
.modal h3{font-size:16px;color:var(--color-primary);margin:0 0 16px}
.form-group{margin-bottom:12px}
.form-group label{display:block;font-size:12px;color:var(--text-muted);margin-bottom:4px}
.form-input,.form-textarea{width:100%;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);outline:none;box-sizing:border-box}
.modal-actions{display:flex;justify-content:flex-end;gap:8px;margin-top:16px}
.btn-cancel{padding:8px 16px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:transparent;color:var(--text-primary);cursor:pointer}
.btn-save{padding:8px 16px;border-radius:var(--radius-md);border:none;background:var(--color-primary);color:white;cursor:pointer;font-weight:600}
.btn-save:disabled{opacity:0.5;cursor:not-allowed}
.skel{height:16px;background:var(--bg-elevated);border-radius:4px;margin-bottom:8px;animation:pulse 1.5s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:0.4}}
</style>
