<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="crud-view modern-page ai-page-b5 ai-panel">
    <div class="view-header glass-card ai-page ai-panel">
      <button class="btn-primary" @click="openCreate">+ 新建</button>
    </div>
    <div class="content-panel glass-card">
      <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
      <div class="toolbar">
        <input v-model="search" placeholder="搜索页面 / 分类..." class="search-input" />
        <button class="btn-refresh" @click="loadData">🔄 刷新</button>
        <button class="btn-refresh" @click="loadPortalMeta">模板页/门户概要</button>
        <button class="btn-refresh" @click="loadPortalMeta2">分类/输出/门户</button>
        <button class="btn-refresh" @click="loadPortalMeta3">设计器/设计清单/门户列表</button>
        <!-- 十类功能5：门户布局（save/delete layout，POST/PUT/POST/DELETE 四真实写端点） -->
        <button class="btn-refresh" @click="layoutOp('savePost')">布局保存(POST)</button>
        <button class="btn-refresh" @click="layoutOp('savePut')">布局保存(PUT)</button>
        <button class="btn-refresh" @click="layoutOp('deletePost')">布局删除(POST)</button>
        <button class="btn-refresh" @click="layoutOp('deleteDel')">布局删除(DELETE)</button>
      </div>
      <div v-if="portalMetaText" class="pm-note">{{ portalMetaText }}</div>
      <div v-if="loading" class="loading-state"><div class="skel" v-for="i in 5" :key="i"></div></div>
      <ListLoadError v-else-if="items.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
      <div v-else-if="items.length === 0" class="empty-state"><div class="empty-icon">🗂️</div><p>暂无门户页面</p></div>
      <table v-else class="data-table">
        <thead><tr><th>名称</th><th>分类</th><th>内容摘要</th><th>操作</th></tr></thead>
        <tbody>
          <tr v-for="item in filtered" :key="item.id">
            <td>{{ item.name||'—' }}</td>
            <td class="mono">{{ item.category||'—' }}</td>
            <td class="val-cell mono">{{ contentPreview(item.content) }}</td>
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
        <h3>{{ showEdit?'编辑':'新建' }}门户页面</h3>
        <div v-if="showEdit && pageMeta" class="form-group" style="opacity:.75;font-size:12px">{{ pageMeta }}</div>
        <div class="form-group"><label>名称</label><input v-model="form.name" placeholder="页面名称" class="form-input" /></div>
        <div class="form-group"><label>分类</label><input v-model="form.category" placeholder="category" class="form-input mono" /></div>
        <div class="form-group"><label>内容（JSON）</label><textarea v-model="form.content" rows="6" placeholder='{"widgets":[...]}' class="form-textarea mono"></textarea></div>
        <p v-if="contentError" class="form-error">JSON 解析失败：{{ contentError }}</p>
        <div class="modal-actions">
          <button class="btn-cancel" @click="closeModal">取消</button>
          <button class="btn-save" :disabled="!form.name?.trim()||!!contentError||saving" @click="saveItem">{{ saving?'保存中…':'保存' }}</button>
        </div>
      </div>
    </div>
  </div>
</template>
<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { useMutation, useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { liveQueryItems } from './liveQueryItems'
import { mutationErrorMessage } from './mutationError'

interface Item {
  id: string
  name?: string
  category?: string
  content?: string
  createTime?: string
}
interface PageForm {
  name?: string
  category?: string
  content?: string
}

const listEp = '/api/portal/assemble/designer/page/list'
const portalMetaText = ref('')
async function loadPortalMeta3() {
  try {
    // 消费 portal designer 三条无参真实路由：设计器清单 / 设计清单 / 门户列表
    const [designer, designs, portals] = await Promise.all([
      api.get('/api/portal/assemble/designer'),
      api.get('/api/portal/design/list'),
      api.get('/api/portal/assemble/designer/portal/list'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    portalMetaText.value = `设计器 ${n(designer)} / 设计清单 ${n(designs)} / 门户 ${n(portals)}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}

// 十类功能5：门户布局 保存/删除（save_layout 读 CreateLayoutRequest{name}；delete_layout 读 body{id}；
// POST/PUT 与 POST/DELETE 为同 handler 双注册，四端点真实消费）。
function portalLayoutWriteSucceeded(resp: any): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (resp.type === 'success') return true
  if (resp.type) return false
  return true
}
async function layoutOp(op: string): Promise<void> {
  try {
    if (op === 'savePost' || op === 'savePut') {
      const name = prompt('布局名称:', '') || ''
      if (!name) return
      if (op === 'savePost') await api.post('/api/portal/assemble/surface/save/layout', { name })
      else await api.put('/api/portal/assemble/surface/save/layout', { name })
      toast.success(`布局已保存 (${op})`)
    } else {
      const id = prompt('布局 ID:', '') || ''
      if (!id || !(await confirmMsg('确定删除该布局？'))) return
      const lastResp: any =
        op === 'deletePost'
          ? await api.post('/api/portal/assemble/surface/delete/layout', { id })
          : await api.delete('/api/portal/assemble/surface/delete/layout', { body: { id } })
      if (!portalLayoutWriteSucceeded(lastResp)) {
        toast.error(lastResp?.message || '操作未生效，请刷新后重试')
        return
      }
      toast.success(`布局已删除 (${op})`)
    }
  } catch (e: any) {
    toast.error(`布局操作失败: ${e?.message ?? ''}`)
  }
}
async function loadPortalMeta2() {
  try {
    // GET templatepage/list/category + output/list + portalcategory/list —— 模板页分类/输出/门户分类
    const [cat, out, portalCat] = await Promise.all([
      api.get('/api/portal/assemble/designer/templatepage/list/category'),
      api.get('/api/portal/assemble/designer/output/list'),
      api.get('/api/portal/assemble/designer/portalcategory/list'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    portalMetaText.value = `模板页分类 ${n(cat)} / 输出 ${n(out)} / 门户分类 ${n(portalCat)}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
async function loadPortalMeta() {
  try {
    // GET templatepage/list + portal/list/summary —— 模板页与门户概要
    const [tpl, summary] = await Promise.all([
      api.get('/api/portal/assemble/designer/templatepage/list'),
      api.get('/api/portal/assemble/designer/portal/list/summary'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    portalMetaText.value = `模板页 ${n(tpl)} / 门户概要 ${n(summary)}`
  } catch (e: any) {
    toast.error(`加载失败: ${e?.message ?? ''}`)
  }
}
const createEp = '/api/portal/assemble/designer/page/create'
const qk = ['PortalPageDesigner', 'list']

const search = ref(''),
  showCreate = ref(false),
  showEdit = ref(false),
  loading = ref(false),
  saving = ref(false)
const items = liveQueryItems<Item>(() => data.value),
  form = ref<PageForm>({}),
  editingId = ref<string | null>(null)
const pageMeta = ref('')
let detailSeq = 0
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
  label: '门户页面设计器加载失败',
})

const filtered = computed(() =>
  search.value
    ? items.value.filter(
        (i) =>
          (i.name || '').toLowerCase().includes(search.value.toLowerCase()) ||
          (i.category || '').toLowerCase().includes(search.value.toLowerCase()),
      )
    : items.value,
)

function contentPreview(content?: string): string {
  if (!content) return '—'
  const s = content.length > 80 ? `${content.slice(0, 80)}…` : content
  return s
}
const contentError = computed(() => {
  const raw = (form.value.content ?? '').trim()
  if (!raw) return ''
  try {
    JSON.parse(raw)
    return ''
  } catch (e) {
    return String(e)
  }
})

function openCreate() {
  form.value = { name: '', category: '', content: '' }
  editingId.value = null
  showCreate.value = true
}
function editItem(item: Item) {
  form.value = {
    name: item.name ?? '',
    category: item.category ?? '',
    content: typeof item.content === 'string' ? item.content : JSON.stringify(item.content ?? '', null, 2),
  }
  editingId.value = item.id
  showEdit.value = true
  void loadPageMeta(item.id)
}
// 消费 page/{id} 详情 + pageversion 版本族 3 条真实 distinct 路由（x_portal_page / x_portal_page_version）
async function loadPageMeta(id: string) {
  const seq = ++detailSeq
  pageMeta.value = ''
  const settle = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const [detail, versions] = await Promise.all([
    settle(api.get(`/api/portal/assemble/designer/page/${encodeURIComponent(id)}`)),
    settle(api.get(`/api/portal/assemble/designer/pageversion/list/page/${encodeURIComponent(id)}`)),
  ])
  if (seq !== detailSeq) return
  const vrows = (Array.isArray((versions as any)?.data) ? (versions as any).data : []) as Array<Record<string, unknown>>
  let latest = ''
  const vid = vrows[0] ? String(vrows[0].id ?? '') : ''
  if (vid) {
    const vd: any = await api
      .get(`/api/portal/assemble/designer/pageversion/${encodeURIComponent(vid)}`)
      .catch(() => null)
    if (seq !== detailSeq) return
    latest = vd?.data?.version ? ` · 最新版本 v${vd.data.version}` : ''
  }
  const cat = (detail as any)?.data?.category ?? '—'
  pageMeta.value = `分类 ${cat} · 版本 ${vrows.length}${latest}`
}
function closeModal() {
  showCreate.value = false
  showEdit.value = false
  form.value = {}
}
const saveM = useMutation({
  onError: (e) => toast.error(mutationErrorMessage(e)),
  mutationFn: async () => {
    // U2 类型化 handler：create 收 {name, category, content:JSON}；save 收 {content:JSON}。
    // 内容为空时用 {} 兜底，避免 save 的 UPDATE content=$1 将列置 NULL 造成降级。
    const raw = (form.value.content ?? '').trim()
    const content = raw ? JSON.parse(raw) : {}
    if (editingId.value) return api.post(`/api/portal/assemble/designer/page/save/${editingId.value}`, { content })
    return api.post(createEp, {
      name: form.value.name ?? '',
      category: form.value.category ?? '',
      content,
    })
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
  mutationFn: async (id: string) => api.post(`/api/portal/assemble/designer/page/delete/${id}`),
  onSuccess: () => {
    qc.invalidateQueries({ queryKey: qk })
  },
})
async function deleteItem(item: Item) {
  if (deletingId.value) return
  if (!(await confirmMsg('确定删除该页面？'))) return
  deletingId.value = item.id
  delM.mutate(item.id, { onSettled: () => (deletingId.value = '') })
}
function loadData() {
  reload()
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
.pm-note{margin-bottom:12px;padding:8px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);border:1px solid var(--border-color);font-size:12px;color:var(--text-secondary)}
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
.empty-icon{font-size:32px;margin-bottom:8px}
.modal-overlay{position:fixed;inset:0;background:var(--bg-overlay);display:flex;align-items:center;justify-content:center;z-index:100}
.modal{padding:24px;width:520px;max-width:90vw}
.modal h3{font-size:16px;color:var(--color-primary);margin:0 0 16px}
.form-group{margin-bottom:12px}
.form-group label{display:block;font-size:12px;color:var(--text-muted);margin-bottom:4px}
.form-input,.form-textarea{width:100%;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);outline:none;box-sizing:border-box}
.form-error{font-size:12px;color:var(--color-danger);margin:0}
.modal-actions{display:flex;justify-content:flex-end;gap:8px;margin-top:16px}
.btn-cancel{padding:8px 16px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:transparent;color:var(--text-primary);cursor:pointer}
.btn-save{padding:8px 16px;border-radius:var(--radius-md);border:none;background:var(--color-primary);color:white;cursor:pointer;font-weight:600}
.btn-save:disabled{opacity:0.5;cursor:not-allowed}
.skel{height:16px;background:var(--bg-elevated);border-radius:4px;margin-bottom:8px;animation:pulse 1.5s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:0.4}}

/* R306-B AI 令牌深度消费：玻璃 / 渐变 / 8px 栅格 / 骨架 / 微交互 */
.crud-view{display:flex;flex-direction:column;gap:var(--ai-grid-2);height:100%}
.view-header{background:var(--ai-gradient-surface);border:1px solid var(--ai-glass-border);border-radius:var(--radius-lg)}
.content-panel{background:var(--ai-glass-bg);backdrop-filter:var(--ai-glass-blur);-webkit-backdrop-filter:var(--ai-glass-blur);border:1px solid var(--ai-glass-border)}
.btn-primary{background:var(--ai-gradient-brand);color:#fff;border:none}
.skel{background:var(--ai-skeleton-base);background-image:linear-gradient(90deg,transparent,var(--ai-skeleton-shine),transparent);background-size:200% 100%;animation:ai-shimmer var(--ai-motion-normal) linear infinite}
@keyframes ai-shimmer{0%{background-position:200% 0}100%{background-position:-200% 0}}
.ai-spring{transition:all var(--ai-motion-fast) var(--ai-ease-spring)}
</style>