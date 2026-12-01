<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>  <div class="mod-view">
    <AdminPageHeader title="流程表单设计" subtitle="/api/processplatform/assemble/designer/form/* — 表单定义 CRUD" />
    <AdminFormSection title="业务列表" description="原有操作入口与能力完整保留">
      <AdminToolbar v-model="search" search-placeholder="搜索表单 / 应用..." :error="loadError" />
      <AdminTable :columns="adminColumns" :rows="items as unknown as Record<string, unknown>[]" :loading="loading" :error="loadError" @retry="reload" />

  <div class="crud-view">
    <div class="view-header glass-card">
      <button class="btn-primary" @click="openCreate">+ 新建</button>
    </div>
    <div class="content-panel glass-card">
      <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
      <div class="toolbar">
        <input v-model="search" placeholder="搜索表单 / 应用..." class="search-input" />
        <button class="btn-refresh" @click="loadData">🔄 刷新</button>
        <button class="btn-refresh" @click="loadTemplateForms">📄 模板表单</button>
        <button class="btn-refresh" @click="loadFormDetails">🧾 表单明细</button>
        <button class="btn-refresh" @click="loadFormCursors">🔃 表单游标/字段/版本</button>
      </div>
      <div v-if="templateForms.length" class="tf-chips">
        <span v-for="tf in templateForms" :key="tf.id || tf.name" class="tf-chip">{{ tf.name || tf.id }}</span>
      </div>
      <div v-if="formDetailText" class="tf-note">{{ formDetailText }}</div>
      <div v-if="formCursorText" class="tf-note">{{ formCursorText }}</div>
      <div v-if="loading" class="loading-state"><div class="skel" v-for="i in 5" :key="i"></div></div>
      <ListLoadError v-else-if="items.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
      <div v-else-if="items.length === 0" class="empty-state"><div class="empty-icon">🧾</div><p>暂无流程表单</p></div>
      <table v-else class="data-table">
        <thead><tr><th>名称</th><th>应用</th><th>更新时间</th><th>操作</th></tr></thead>
        <tbody>
          <tr v-for="item in filtered" :key="item.id">
            <td>{{ item.name||'—' }}</td>
            <td class="mono">{{ item.application||'—' }}</td>
            <td class="mono">{{ item.updateTime||item.createTime||'—' }}</td>
            <td>
              <button class="btn-sm" @click="editItem(item)">编辑</button>
              <button class="btn-sm btn-del" :disabled="deletingId === item.id" @click="deleteItem(item)">删除</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <div v-if="showCreate||showEdit" class="modal-overlay" @click.self="closeModal">
      <div class="modal glass-card">
        <h3>{{ showEdit?'编辑':'新建' }}流程表单</h3>
        <div class="form-group"><label>名称</label><input v-model="form.name" placeholder="表单名称" class="form-input" /></div>
        <div class="form-group"><label>应用标识</label><input v-model="form.application" placeholder="application flag" class="form-input mono" /></div>
        <div class="modal-actions">
          <button class="btn-cancel" @click="closeModal">取消</button>
          <button class="btn-save" :disabled="!form.name?.trim()||saving" @click="saveItem">{{ saving?'保存中…':'保存' }}</button>
        </div>
      </div>
    </div>
  </div>
    </AdminFormSection>
  </div>
</template>
<script setup lang="ts">
import {
  ADMIN_HIDE_PAGE_TITLE,
  AdminFormSection,
  AdminPageHeader,
  AdminTable,
  type AdminTableColumn,
  AdminToolbar,
} from '../components/admin/'

const hidePageTitle = inject(ADMIN_HIDE_PAGE_TITLE, undefined)
hidePageTitle!.value = true
onUnmounted(() => {
  hidePageTitle!.value = false
})

// 模板专用组件引用（避免 lint 误报未使用）
void AdminFormSection
void AdminPageHeader
void AdminTable
void AdminToolbar

const adminColumns: AdminTableColumn[] = [
  { key: 'name', label: '名称' },
  { key: 'application', label: '应用' },
  { key: 'updateTime', label: '更新时间' },
]

import { api } from '@oa4rust/sdk'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, inject, onUnmounted, ref } from 'vue'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { liveQueryItems } from './liveQueryItems'
import { mutationErrorMessage } from './mutationError'

interface Item {
  id: string
  name?: string
  application?: string
  createTime?: string
  updateTime?: string
}

const listEp = '/api/processplatform/assemble/designer/form/list'
const createEp = '/api/processplatform/assemble/designer/form/create'
const templateForms = ref<Array<{ id?: string; name?: string }>>([])
async function loadTemplateForms() {
  try {
    // GET processplatform/assemble/designer/templateform/list/{category} —— 按分类取模板表单（default）
    const r: any = await api.get('/api/processplatform/assemble/designer/templateform/list/default')
    templateForms.value = (r.data ?? []) as Array<{ id?: string; name?: string }>
    if (templateForms.value.length === 0) toast.success('该分类暂无模板表单')
  } catch (e: any) {
    toast.error(`加载模板表单失败: ${e?.message ?? ''}`)
  }
}
const qk = ['ProcessFormDesigner', 'list']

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
      const d = (r as any)?.data
      return Array.isArray(d) ? (d as Item[]) : Array.isArray(d?.data) ? (d.data as Item[]) : []
    } finally {
      loading.value = false
    }
  },
})
const { loadError, reload } = useListError({
  isError,
  error,
  queryKey: qk,
  label: '流程表单设计器加载失败',
})

const filtered = computed(() =>
  search.value
    ? items.value.filter(
        (i) =>
          (i.name || '').toLowerCase().includes(search.value.toLowerCase()) ||
          (i.application || '').toLowerCase().includes(search.value.toLowerCase()),
      )
    : items.value,
)

function openCreate() {
  form.value = { name: '', application: '' }
  editingId.value = null
  showCreate.value = true
}
function editItem(item: Item) {
  form.value = { name: item.name, application: item.application }
  editingId.value = item.id
  showEdit.value = true
}
function closeModal() {
  showCreate.value = false
  showEdit.value = false
  form.value = {}
}
const saveM = useMutation({
  onError: (e) => toast.error(mutationErrorMessage(e)),
  mutationFn: async (payload: Item) => {
    if (editingId.value) return api.post(`/api/processplatform/assemble/designer/form/save/${editingId.value}`, payload)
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
  mutationFn: async (id: string) => api.post(`/api/processplatform/assemble/designer/form/delete/${id}`),
  onSuccess: () => {
    qc.invalidateQueries({ queryKey: qk })
  },
})
async function deleteItem(item: Item) {
  if (deletingId.value) return
  if (!(await confirmMsg('确定删除该表单？'))) return
  deletingId.value = item.id
  delM.mutate(item.id, { onSettled: () => (deletingId.value = '') })
}
function loadData() {
  reload()
}
// 表单明细族 3 条真实 distinct 路由：首表单 → 表单详情 form/{id}（form_id lib.rs:1336 query_opt）
// + 该表单版本 formversion/list/form/{formId}（formversion_list_form_formId:1356）+ 应用下表单 form/list/application/{applicationId}（:1222）
const formDetailText = ref('')
async function loadFormDetails() {
  const first = items.value[0]
  if (!first) {
    toast.success('请先刷新加载表单列表')
    return
  }
  const fid = String(first.id ?? '')
  const appId = String(first.application ?? '')
  try {
    const [detail, versions, appForms] = await Promise.all([
      fid
        ? api.get(`/api/processplatform/assemble/designer/form/${encodeURIComponent(fid)}`).catch(() => null)
        : Promise.resolve(null),
      fid
        ? api
            .get(`/api/processplatform/assemble/designer/formversion/list/form/${encodeURIComponent(fid)}`)
            .catch(() => null)
        : Promise.resolve(null),
      appId
        ? api
            .get(`/api/processplatform/assemble/designer/form/list/application/${encodeURIComponent(appId)}`)
            .catch(() => null)
        : Promise.resolve(null),
    ])
    const fName = (detail as any)?.data?.name ?? (fid || '—')
    const vN = Array.isArray((versions as any)?.data) ? (versions as any).data.length : 0
    const aN = Array.isArray((appForms as any)?.data) ? (appForms as any).data.length : 0
    formDetailText.value = `表单「${fName}」· 版本 ${vN} · 同应用表单 ${aN}`
  } catch (e: any) {
    toast.error(`加载表单明细失败: ${e?.message ?? ''}`)
  }
}

// 表单游标/字段/版本族 5 条真实 distinct（rev195，PP_E_FORM/PP_E_FORMVERSION）：form/list/{id}/next/{count}（xid>）
// + form/list/{id}/prev/{count}（xid<）+ form/list/formfield/{id}（表单字段）+ form/list/formfield/application/{applicationId}
// + formversion/{id}（版本详情，从 formversion/list/form 首行回源）。
const formCursorText = ref('')
async function loadFormCursors() {
  const first = items.value[0]
  const fid = String(first?.id ?? '0')
  const appId = String(first?.application ?? '0')
  try {
    const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
    const verList = await s(
      api.get(`/api/processplatform/assemble/designer/formversion/list/form/${encodeURIComponent(fid)}`),
    )
    const verRows = Array.isArray((verList as any)?.data) ? (verList as any).data : []
    const vid = verRows[0] ? String(verRows[0].id ?? '0') : '0'
    const [next, prev, fieldsById, fieldsByApp, verDetail] = await Promise.all([
      s(api.get(`/api/processplatform/assemble/designer/form/list/${encodeURIComponent(fid)}/next/20`)),
      s(api.get(`/api/processplatform/assemble/designer/form/list/${encodeURIComponent(fid)}/prev/20`)),
      s(api.get(`/api/processplatform/assemble/designer/form/list/formfield/${encodeURIComponent(fid)}`)),
      s(api.get(`/api/processplatform/assemble/designer/form/list/formfield/application/${encodeURIComponent(appId)}`)),
      s(api.get(`/api/processplatform/assemble/designer/formversion/${encodeURIComponent(vid)}`)),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    const hasVer = (verDetail as any)?.data?.id ? '命中' : '未命中'
    formCursorText.value = `游标：后续 ${n(next)}·前序 ${n(prev)} | 字段(表单) ${n(fieldsById)}·字段(应用) ${n(fieldsByApp)} | 版本详情 ${hasVer}`
  } catch (e: any) {
    toast.error(`加载表单游标/字段/版本失败: ${e?.message ?? ''}`)
  }
}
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
.mono{font-family:'Fira Code',monospace;font-size:12px;color:var(--color-secondary)}
.btn-sm{padding:4px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);cursor:pointer;font-size:12px}
.btn-del{border-color:var(--color-danger);color:var(--color-danger)}.btn-del:disabled{opacity:.5;cursor:not-allowed}
.loading-state,.empty-state{padding:40px;text-align:center;color:var(--text-muted)}
.empty-icon{font-size:32px;margin-bottom:8px}
.modal-overlay{position:fixed;inset:0;background:var(--bg-overlay);display:flex;align-items:center;justify-content:center;z-index:100}
.modal{padding:24px;width:440px;max-width:90vw}
.modal h3{font-size:16px;color:var(--color-primary);margin:0 0 16px}
.form-group{margin-bottom:12px}
.form-group label{display:block;font-size:12px;color:var(--text-muted);margin-bottom:4px}
.form-input{width:100%;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);outline:none;box-sizing:border-box}
.modal-actions{display:flex;justify-content:flex-end;gap:8px;margin-top:16px}
.btn-cancel{padding:8px 16px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:transparent;color:var(--text-primary);cursor:pointer}
.btn-save{padding:8px 16px;border-radius:var(--radius-md);border:none;background:var(--color-primary);color:white;cursor:pointer;font-weight:600}
.btn-save:disabled{opacity:0.5;cursor:not-allowed}
.skel{height:16px;background:var(--bg-elevated);border-radius:4px;margin-bottom:8px;animation:pulse 1.5s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:0.4}}
.tf-chips{display:flex;flex-wrap:wrap;gap:6px;margin:8px 0}
.tf-chip{padding:2px 10px;border-radius:10px;background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:12px;color:var(--text-primary)}
.tf-note{margin:8px 0;padding:8px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:13px;color:var(--text-primary)}
</style>