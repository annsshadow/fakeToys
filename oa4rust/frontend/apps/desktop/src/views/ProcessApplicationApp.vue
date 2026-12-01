<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>  <div class="mod-view modern-page ai-page-b5 ai-panel">
    <AdminPageHeader title="流程应用管理" subtitle="/api/program_center/application/* — 流程应用 CRUD 与设计器读取" />
    <AdminFormSection title="业务列表" description="原有操作入口与能力完整保留">
      <AdminToolbar v-model="search" search-placeholder="搜索名称 / 应用 ID..." :error="loadError" />
      <AdminTable :columns="adminColumns" :rows="items as unknown as Record<string, unknown>[]" :loading="loading" :error="loadError" @retry="reload" />

  <div class="crud-view">
    <div class="view-header glass-card">
      <button class="btn-primary" @click="openCreate">+ 新建</button>
    </div>
    <div class="content-panel glass-card">
      <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
      <div class="toolbar">
        <input v-model="search" placeholder="搜索名称 / 应用 ID..." class="search-input" />
        <button class="btn-refresh" @click="loadData">🔄 刷新</button>
        <button class="btn-refresh" @click="loadCategories">📁 分类</button>
        <button class="btn-refresh" @click="loadDesignerApp">🧩 设计器应用明细</button>
        <button class="btn-refresh" @click="loadSurfaceApp">🌐 表面应用信息</button>
        <button class="btn-refresh" @click="readWithFlag" title="POST application|process|edition/{id}/{onlyRemoveNotCompleted}（十类功能5）">📦 版本读取</button>
      </div>
      <div v-if="categories.length" class="cat-chips">
        <span v-for="c in categories" :key="c.id || c.name" class="cat-chip">{{ c.name || c.id }}</span>
      </div>
      <div v-if="designerText" class="qv-note">{{ designerText }}</div>
      <div v-if="surfaceText" class="qv-note">{{ surfaceText }}</div>
      <div v-if="loading" class="loading-state"><div class="skel" v-for="i in 5" :key="i"></div></div>
      <ListLoadError v-else-if="items.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
      <div v-else-if="items.length === 0" class="empty-state"><div class="empty-icon">🧩</div><p>暂无应用</p></div>
      <table v-else class="data-table">
        <thead><tr><th>名称</th><th>应用 ID</th><th>描述</th><th>禁用</th><th>创建时间</th><th>操作</th></tr></thead>
        <tbody>
          <tr v-for="item in filtered" :key="item.id">
            <td>{{ item.name||'—' }}</td>
            <td class="mono">{{ item.appId||'—' }}</td>
            <td class="desc-cell">{{ item.description||'—' }}</td>
            <td>{{ item.disable?'是':'否' }}</td>
            <td>{{ fmtTime(item.createTime) }}</td>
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
        <h3>{{ showEdit?'编辑':'新建' }}应用</h3>
        <div class="form-group"><label>名称</label><input v-model="form.name" placeholder="应用名称" class="form-input" /></div>
        <div class="form-group"><label>应用 ID</label><input v-model="form.appId" placeholder="appId" class="form-input mono" /></div>
        <div class="form-group"><label>描述</label><textarea v-model="form.description" rows="3" placeholder="描述" class="form-textarea"></textarea></div>
        <div class="form-group" v-if="showEdit">
          <label><input type="checkbox" v-model="form.disable" /> 禁用</label>
        </div>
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
  { key: 'appId', label: '应用 ID' },
  { key: 'description', label: '描述' },
  { key: 'disable', label: '禁用' },
  { key: 'createTime', label: '创建时间' },
]

import { api } from '@oa4rust/sdk'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, inject, onUnmounted, ref } from 'vue'
import { formatServerDateTime } from '../utils/date'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { liveQueryItems } from './liveQueryItems'
import { mutationErrorMessage } from './mutationError'

interface Item {
  id: string
  name?: string
  appId?: string
  description?: string
  disable?: boolean
  creator?: string
  createTime?: string
}
interface AppForm {
  name?: string
  appId?: string
  description?: string
  disable?: boolean
}

const listEp = '/api/program_center/application/list'
const createEp = '/api/program_center/application/create'
const qk = ['ProcessApplication', 'list']

const search = ref(''),
  showCreate = ref(false),
  showEdit = ref(false),
  loading = ref(false),
  saving = ref(false)
const items = liveQueryItems<Item>(() => data.value),
  form = ref<AppForm>({}),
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
  label: '流程应用管理加载失败',
})

const filtered = computed(() =>
  search.value
    ? items.value.filter(
        (i) =>
          (i.name || '').toLowerCase().includes(search.value.toLowerCase()) ||
          (i.appId || '').toLowerCase().includes(search.value.toLowerCase()),
      )
    : items.value,
)

function openCreate() {
  form.value = { name: '', appId: '', description: '' }
  editingId.value = null
  showCreate.value = true
}
function editItem(item: Item) {
  form.value = {
    name: item.name ?? '',
    appId: item.appId ?? '',
    description: item.description ?? '',
    disable: Boolean(item.disable),
  }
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
  mutationFn: async () => {
    // 后端 typed request 用 snake_case app_id（无 serde rename），payload 按此口径发送。
    const payload: Record<string, unknown> = {
      name: form.value.name ?? '',
      app_id: form.value.appId ?? '',
      description: form.value.description ?? '',
    }
    if (editingId.value) {
      payload.disable = Boolean(form.value.disable)
      return api.post(`/api/program_center/application/save/${editingId.value}`, payload)
    }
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
  saveM.mutate()
}
const deletingId = ref('')
const delM = useMutation({
  onError: (e) => toast.error(mutationErrorMessage(e)),
  mutationFn: async (id: string) => api.post(`/api/program_center/application/delete/${id}`),
  onSuccess: () => {
    qc.invalidateQueries({ queryKey: qk })
  },
})
async function deleteItem(item: Item) {
  if (deletingId.value) return
  if (!(await confirmMsg('确定删除该应用？'))) return
  deletingId.value = item.id
  delM.mutate(item.id, { onSettled: () => (deletingId.value = '') })
}
const categories = ref<Array<{ id?: string; name?: string }>>([])
// 十类功能5：按 onlyRemoveNotCompleted 选项读取 应用/流程/流程版本 详情
// （POST application/{id}/{flag} · process/{id}/{flag} · process/edition/{id}/{flag}，均为真实 SELECT）
async function readWithFlag() {
  const appId = prompt('应用 ID (application xid):', '') || ''
  if (!appId) return
  const procId = prompt('流程 ID (process xid，可空):', '') || ''
  const flag = prompt('onlyRemoveNotCompleted (true/false):', 'false') || 'false'
  const e = encodeURIComponent
  try {
    const [app, proc, edition] = await Promise.all([
      api.post(`/api/processplatform/assemble/designer/application/${e(appId)}/${flag}`, {}),
      procId
        ? api.post(`/api/processplatform/assemble/designer/process/${e(procId)}/${flag}`, {})
        : Promise.resolve(null),
      procId
        ? api.post(`/api/processplatform/assemble/designer/process/edition/${e(procId)}/${flag}`, {})
        : Promise.resolve(null),
    ])
    const name = (r: any) => (r as any)?.data?.name || (r as any)?.data?.xname || '—'
    toast.info(`应用「${name(app)}」${proc ? ` · 流程「${name(proc)}」` : ''}${edition ? ' · 版本已读取' : ''}`)
  } catch (err: any) {
    toast.error(`版本读取失败: ${err?.message ?? ''}`)
  }
}

async function loadCategories() {
  try {
    // GET processplatform/assemble/designer/applicationcategory/list —— 流程应用分类
    const r: any = await api.get('/api/processplatform/assemble/designer/applicationcategory/list')
    categories.value = (r.data ?? []) as Array<{ id?: string; name?: string }>
    if (categories.value.length === 0) toast.success('暂无分类')
  } catch (e: any) {
    toast.error(`加载分类失败: ${e?.message ?? ''}`)
  }
}

function loadData() {
  reload()
}
// 设计器流程应用族 3 条真实 distinct 路由：按分类列应用 application/list/applicationcategory/{cat}
// → 首应用 → 应用详情 application/{id} + 应用权限 application/permission/{id}（均读 PP_E_APPLICATION，投影各异）
const designerText = ref('')
async function loadDesignerApp() {
  try {
    const catResp: any = await api.get('/api/processplatform/assemble/designer/applicationcategory/list')
    const cats = (Array.isArray(catResp?.data) ? catResp.data : []) as Array<Record<string, unknown>>
    const cat = cats[0] ? String(cats[0].id ?? cats[0].name ?? '') : ''
    const appResp: any = cat
      ? await api
          .get(`/api/processplatform/assemble/designer/application/list/applicationcategory/${encodeURIComponent(cat)}`)
          .catch(() => null)
      : null
    const apps = (Array.isArray(appResp?.data?.data) ? appResp.data.data : (appResp?.data ?? [])) as Array<
      Record<string, unknown>
    >
    const appId = apps[0] ? String(apps[0].id ?? '') : ''
    const [detail, perm] = await Promise.all([
      appId
        ? api.get(`/api/processplatform/assemble/designer/application/${encodeURIComponent(appId)}`).catch(() => null)
        : Promise.resolve(null),
      appId
        ? api
            .get(`/api/processplatform/assemble/designer/application/permission/${encodeURIComponent(appId)}`)
            .catch(() => null)
        : Promise.resolve(null),
    ])
    const dName = (detail as any)?.data?.name ?? (appId || '—')
    const pKeys = perm && (perm as any).data?.permissions ? Object.keys((perm as any).data.permissions).length : 0
    designerText.value = `分类 ${cats.length} · 应用「${dName}」· 权限项 ${pKeys}`
  } catch (e: any) {
    toast.error(`加载设计器应用明细失败: ${e?.message ?? ''}`)
  }
}
// 表面流程应用族 3 条真实 distinct 路由（surface，均以流程应用 id 定位，投影/表各异）：
// 是否管理员 application/{flag}/is/manager（读 PP_E_APPLICATION 单条）
// → 应用图标 application/{flag}/icon（同表 icon 变体路由）+ 应用数据字典列表 applicationdict/list/application/{applicationFlag}（读 PP_E_APPLICATIONDICT，WHERE xapplication=$1）
const surfaceText = ref('')
async function loadSurfaceApp() {
  try {
    const catResp: any = await api.get('/api/processplatform/assemble/designer/applicationcategory/list')
    const cats = (Array.isArray(catResp?.data) ? catResp.data : []) as Array<Record<string, unknown>>
    const cat = cats[0] ? String(cats[0].id ?? cats[0].name ?? '') : ''
    const appResp: any = cat
      ? await api
          .get(`/api/processplatform/assemble/designer/application/list/applicationcategory/${encodeURIComponent(cat)}`)
          .catch(() => null)
      : null
    const apps = (Array.isArray(appResp?.data?.data) ? appResp.data.data : (appResp?.data ?? [])) as Array<
      Record<string, unknown>
    >
    const appId = apps[0] ? String(apps[0].id ?? '') : ''
    if (!appId) {
      surfaceText.value = '暂无流程应用可查表面信息'
      return
    }
    const [mgr, icon, dict] = await Promise.all([
      api
        .get(`/api/processplatform/assemble/surface/application/${encodeURIComponent(appId)}/is/manager`)
        .catch(() => null),
      api.get(`/api/processplatform/assemble/surface/application/${encodeURIComponent(appId)}/icon`).catch(() => null),
      api
        .get(`/api/processplatform/assemble/surface/applicationdict/list/application/${encodeURIComponent(appId)}`)
        .catch(() => null),
    ])
    const isMgr = (mgr as any)?.data?.id ? '有权' : '未命中'
    const hasIcon = (icon as any)?.data?.id ? '有' : '无'
    const dictCount = Array.isArray((dict as any)?.data) ? (dict as any).data.length : 0
    surfaceText.value = `应用「${appId}」· 管理员权限 ${isMgr} · 图标 ${hasIcon} · 数据字典 ${dictCount} 项`
  } catch (e: any) {
    toast.error(`加载表面应用信息失败: ${e?.message ?? ''}`)
  }
}
function fmtTime(t?: string) {
  return t ? formatServerDateTime(t) : ''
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
.desc-cell{max-width:220px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.mono{font-family:'Fira Code',monospace;font-size:12px;color:var(--color-secondary)}
.btn-sm{padding:4px 10px;border-radius:var(--radius-sm);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);cursor:pointer;font-size:12px}
.btn-del{border-color:var(--color-danger);color:var(--color-danger)}.btn-del:disabled{opacity:.5;cursor:not-allowed}
.loading-state,.empty-state{padding:40px;text-align:center;color:var(--text-muted)}
.empty-icon{font-size:32px;margin-bottom:8px}
.modal-overlay{position:fixed;inset:0;background:var(--bg-overlay);display:flex;align-items:center;justify-content:center;z-index:100}
.modal{padding:24px;width:460px;max-width:90vw}
.modal h3{font-size:16px;color:var(--color-primary);margin:0 0 16px}
.form-group{margin-bottom:12px}
.form-group label{font-size:13px;color:var(--text-primary);display:flex;align-items:center;gap:8px}
.form-group label:first-child{display:block;font-size:12px;color:var(--text-muted)}
.form-input,.form-textarea{width:100%;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);outline:none;box-sizing:border-box}
.modal-actions{display:flex;justify-content:flex-end;gap:8px;margin-top:16px}
.btn-cancel{padding:8px 16px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:transparent;color:var(--text-primary);cursor:pointer}
.btn-save{padding:8px 16px;border-radius:var(--radius-md);border:none;background:var(--color-primary);color:white;cursor:pointer;font-weight:600}
.btn-save:disabled{opacity:0.5;cursor:not-allowed}
.skel{height:16px;background:var(--bg-elevated);border-radius:4px;margin-bottom:8px;animation:pulse 1.5s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:0.4}}
.cat-chips{display:flex;flex-wrap:wrap;gap:6px;margin:8px 0}
.cat-chip{padding:2px 10px;border-radius:10px;background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:12px;color:var(--text-primary)}
.qv-note{margin:8px 0;padding:8px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:13px;color:var(--text-primary)}
</style>