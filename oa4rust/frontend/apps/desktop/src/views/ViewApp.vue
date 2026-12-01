<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="mod-view modern-page ai-page-b5 ai-panel">
    <div class="view-header glass-card ai-page ai-panel">
    </div>
    <div class="content-panel glass-card">
      <div class="toolbar">
        <button class="btn-primary" @click="loadViews">刷新</button>
        <button class="btn-primary" @click="loadViewCategories">视图分类</button>
        <button class="btn-primary" @click="loadFieldConfigs">字段配置</button>
      </div>
      <div v-if="metaText" class="meta-note">{{ metaText }}</div>
      <div class="list-panel">
        <ListLoadError v-if="views.length > 0 && loadError" mode="banner" :message="loadError" @retry="loadViews" />
        <div v-if="loading" class="loading-row"><div class="sk" v-for="i in 5" :key="i"></div></div>
        <ListLoadError v-else-if="views.length === 0 && loadError" mode="empty" :message="loadError" @retry="loadViews" />
        <div v-else-if="views.length===0" class="empty ai-empty"><div class="ei">📊</div><p>暂无视图数据</p><p class="ai-empty-hint">点击「刷新」或「视图分类」加载数据</p></div>
        <div v-else class="item-table">
          <div class="table-header">
            <span class="col-name">视图名称</span>
            <span class="col-id">ID</span>
            <span class="col-actions">操作</span>
          </div>
          <div v-for="v in views" :key="v.id" class="table-row glass-card">
            <span class="col-name">{{ v.name || v.viewName || v.title || '未命名' }}</span>
            <span class="col-id font-mono">{{ v.id?.slice(0,8) }}...</span>
            <span class="col-actions">
              <button class="btn-sm" @click="viewData(v)">查看数据</button>
              <button class="btn-sm" @click="viewDetail(v)">详情</button>
              <button class="btn-sm danger" @click="removeView(v)">删除</button>
            </span>
          </div>
        </div>
      </div>
    </div>
    <!-- Detail modal -->
    <div v-if="detail.open" class="modal-overlay" @click.self="detail.open=false">
      <div class="modal glass-card">
        <div class="modal-header">
          <h3>视图详情</h3>
          <button class="btn-close" @click="detail.open=false">✕</button>
        </div>
        <div v-if="detail.loading" class="loading-row"><div class="sk" v-for="i in 3" :key="i"></div></div>
        <div v-else class="detail-body">
          <div class="detail-row"><span class="detail-k">名称</span><span class="detail-v">{{ detail.name || '—' }}</span></div>
          <div class="detail-row"><span class="detail-k">ID</span><span class="detail-v font-mono">{{ detail.id }}</span></div>
          <div class="detail-row"><span class="detail-k">所属分类</span><span class="detail-v">{{ detail.categoryCount }} 个</span></div>
          <div class="detail-row"><span class="detail-k">字段配置</span><span class="detail-v">{{ detail.fieldCount }} 条</span></div>
        </div>
      </div>
    </div>
    <!-- Data modal -->
    <div v-if="activeView" class="modal-overlay" @click.self="activeView=null">
      <div class="modal glass-card">
        <div class="modal-header">
          <h3>{{ activeView.name || activeView.id }}</h3>
          <button class="btn-close" @click="activeView=null">✕</button>
        </div>
        <div v-if="dataLoading" class="loading-row"><div class="sk" v-for="i in 3" :key="i"></div></div>
        <div v-else class="result-table-wrap">
          <ListLoadError v-if="dataResult.length > 0 && viewError" mode="banner" :message="viewError" @retry="viewData(activeView)" />
          <table v-if="dataResult.length > 0" class="result-table">
            <thead><tr><th v-for="k in cols" :key="k">{{ k }}</th></tr></thead>
            <tbody>
              <tr v-for="(row, ri) in dataResult" :key="ri">
                <td v-for="k in cols" :key="k">{{ row[k] ?? '-' }}</td>
              </tr>
            </tbody>
          </table>
          <ListLoadError v-else-if="dataResult.length === 0 && viewError" mode="empty" :message="viewError" @retry="viewData(activeView)" />
          <div v-else class="empty-result">无数据</div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { ref } from 'vue'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'

type ViewItem = { id: string; name?: string; viewName?: string; title?: string }

const loading = ref(false)
const loadError = ref('')
const views = ref<ViewItem[]>([])
const activeView = ref<ViewItem | null>(null)
const dataLoading = ref(false)
const dataResult = ref<Record<string, unknown>[]>([])
const viewError = ref('')
const cols = ref<string[]>([])

// 视图详情：并发消费 view/{id} + viewcategory/list/view/{viewId} + viewfieldconfig/list/view/{viewId}
const detail = ref({ open: false, loading: false, id: '', name: '', categoryCount: 0, fieldCount: 0 })
async function viewDetail(v: ViewItem) {
  detail.value = {
    open: true,
    loading: true,
    id: v.id,
    name: v.name || v.viewName || v.title || '',
    categoryCount: 0,
    fieldCount: 0,
  }
  const settle = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const [main, cats, fields] = await Promise.all([
    settle(api.get(`/api/view/${v.id}`)),
    settle(api.get(`/api/viewcategory/list/view/${v.id}`)),
    settle(api.get(`/api/viewfieldconfig/list/view/${v.id}`)),
  ])
  const m: any = (main as any)?.data
  if (m && typeof m === 'object') detail.value.name = String(m.name ?? m.viewName ?? detail.value.name)
  const cd = (cats as any)?.data
  detail.value.categoryCount = Array.isArray(cd) ? cd.length : 0
  const fd = (fields as any)?.data
  detail.value.fieldCount = Array.isArray(fd) ? fd.length : 0
  detail.value.loading = false
}
// 删除视图响应信封守卫：type 为主、不强求 named bool
function viewDeleteWriteSucceeded(resp: any): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (resp.type === 'success') return true
  if (resp.type) return false
  return true
}
// 删除视图：DELETE view/{id}（owner/admin 门禁）
async function removeView(v: ViewItem) {
  if (!(await confirmMsg('确认删除该视图？'))) return
  try {
    const lastResp: any = await api.delete(`/api/view/${v.id}`)
    if (!viewDeleteWriteSucceeded(lastResp)) {
      toast.error(lastResp?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success('已删除')
    loadViews()
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
  }
}

const metaText = ref('')
async function loadViewCategories() {
  try {
    // GET /api/viewcategory/list/all —— 视图分类
    const r: any = await api.get('/api/viewcategory/list/all')
    const n = Array.isArray(r.data) ? r.data.length : 0
    metaText.value = `视图分类：${n} 个`
  } catch (e: any) {
    toast.error(`加载分类失败: ${e?.message ?? ''}`)
  }
}
async function loadFieldConfigs() {
  try {
    // GET /api/viewfieldconfig/list/all —— 视图字段配置
    const r: any = await api.get('/api/viewfieldconfig/list/all')
    const n = Array.isArray(r.data) ? r.data.length : 0
    metaText.value = `字段配置：${n} 条`
  } catch (e: any) {
    toast.error(`加载字段配置失败: ${e?.message ?? ''}`)
  }
}

async function loadViews() {
  loading.value = true
  loadError.value = ''
  try {
    const r = await api.get('/api/view/list/all')
    views.value = r.data ?? []
  } catch (e) {
    // 失败保留旧视图并显式报错，不能和「真的没有视图」混成同一种空态。
    loadError.value = describeListError('视图列表加载失败', e)
  } finally {
    loading.value = false
  }
}

async function viewData(v: ViewItem) {
  activeView.value = v
  dataLoading.value = true
  dataResult.value = []
  cols.value = []
  viewError.value = ''
  try {
    // 真实路由为 view/viewdata/list/{id}/next/{count}。
    const r = await api.post(`/api/view/viewdata/list/${v.id}/next/50`, {})
    const list = r.data?.list ?? r.data ?? []
    dataResult.value = Array.isArray(list) ? list : []
    if (dataResult.value.length > 0) cols.value = Object.keys(dataResult.value[0])
  } catch (e) {
    // 失败必须显式报错，不能和「这个视图真的无数据」混成同一种空态。
    viewError.value = describeListError('视图数据加载失败', e)
  } finally {
    dataLoading.value = false
  }
}

loadViews()
</script>

<style scoped>
.mod-view{display:flex;flex-direction:column;gap:var(--ai-grid-2);height:100%;padding:var(--ai-grid-3);background:var(--ai-gradient-surface);border-radius:var(--ai-grid-2)}
.view-header{padding:var(--ai-grid-2) var(--ai-grid-3);background:var(--ai-gradient-surface);border:1px solid var(--ai-glass-border);backdrop-filter:var(--ai-glass-blur);border-radius:var(--ai-grid-2)}
.view-header h1{font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:20px;color:var(--color-primary);margin:0 0 4px;text-shadow:0 0 15px var(--color-primary-glow)}
.subtitle{font-size:12px;color:var(--text-muted);margin:0;font-family:'JetBrains Mono',monospace}
.content-panel{flex:1;overflow-y:auto;padding:var(--ai-grid-2);display:flex;flex-direction:column;gap:var(--ai-grid-2);background:var(--ai-glass-bg);border:1px solid var(--ai-glass-border);backdrop-filter:var(--ai-glass-blur);box-shadow:var(--ai-glass-shadow);border-radius:var(--ai-grid-2)}
.toolbar{display:flex;gap:8px}
.meta-note{margin:8px 0;padding:8px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:12px;color:var(--text-secondary)}
.btn-primary{padding:8px 20px;background:var(--ai-gradient-brand);color:#fff;border:none;border-radius:var(--radius-md);font-size:13px;cursor:pointer;font-weight:600;box-shadow:var(--ai-shadow-1);transition:transform var(--ai-motion-fast) var(--ai-ease-spring)}
.btn-primary:hover{transform:translateY(-1px)}
.list-panel{flex:1}
.item-table{display:flex;flex-direction:column;gap:8px}
.table-header{display:grid;grid-template-columns:2fr 1fr 120px;padding:8px 12px;background:var(--bg-elevated);border-radius:var(--radius-sm);font-size:12px;color:var(--text-muted);font-weight:600}
.table-row{display:grid;grid-template-columns:2fr 1fr 120px;padding:12px;align-items:center;transition:all var(--transition-fast);border:1px solid var(--border-subtle);border-radius:var(--radius-md);background:var(--bg-elevated)}
.table-row:hover{border-color:var(--color-primary)}
.col-name{font-size:14px;font-weight:500;color:var(--text-primary)}
.col-id{font-size:11px;color:var(--text-muted);font-family:'JetBrains Mono',monospace}
.btn-sm{padding:4px 10px;background:transparent;border:1px solid var(--border-subtle);color:var(--text-secondary);border-radius:var(--radius-sm);font-size:12px;cursor:pointer;margin-right:4px}
.btn-sm:hover{border-color:var(--color-primary);color:var(--color-primary)}
.btn-sm.danger{border-color:var(--color-error);color:var(--color-error)}
.detail-body{display:flex;flex-direction:column;gap:2px}
.detail-row{display:flex;justify-content:space-between;gap:12px;padding:8px 0;border-bottom:1px solid var(--border-subtle)}
.detail-k{color:var(--text-muted);font-size:13px}
.detail-v{color:var(--text-primary);font-size:13px;text-align:right;word-break:break-all}
.empty,.loading-row{display:flex;flex-direction:column;align-items:center;justify-content:center;padding:40px;color:var(--text-muted);gap:12px;flex:1}
.ei{font-size:48px;opacity:0.4}
.sk{height:40px;border-radius:var(--radius-md);background:linear-gradient(90deg,var(--ai-skeleton-base) 25%,var(--ai-skeleton-shine) 50%,var(--ai-skeleton-base) 75%);background-size:200% 100%;animation:ai-shimmer 1.6s var(--ai-ease-spring) infinite}
@keyframes ai-shimmer{0%{background-position:200% 0}100%{background-position:-200% 0}}
@keyframes pulse{0%,100%{opacity:.4}50%{opacity:.8}}
.modal-overlay{position:fixed;inset:0;background:var(--bg-overlay);display:flex;align-items:center;justify-content:center;z-index:100}
.modal{background:var(--bg-surface);border:1px solid var(--border-subtle);border-radius:var(--radius-lg);padding:24px;width:800px;max-width:95vw;max-height:85vh;display:flex;flex-direction:column;overflow:hidden}
.modal-header{display:flex;align-items:center;justify-content:space-between;margin-bottom:16px;flex-shrink:0}
.modal-header h3{font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);color:var(--color-primary);margin:0;font-size:15px}
.btn-close{background:none;border:none;color:var(--text-muted);font-size:18px;cursor:pointer}
.btn-close:hover{color:var(--color-error)}
.result-table-wrap{flex:1;overflow:auto}
.result-table{width:100%;border-collapse:collapse;font-size:13px}
.result-table th{background:var(--bg-elevated);color:var(--color-primary);padding:8px 12px;text-align:left;font-weight:600;border:1px solid var(--border-subtle);position:sticky;top:0}
.result-table td{padding:6px 12px;border:1px solid var(--border-subtle);color:var(--text-secondary)}
.result-table tr:hover td{background:var(--color-primary-soft);color:var(--text-primary)}
.empty-result{color:var(--text-muted);text-align:center;padding:20px}
.font-mono{font-family:'JetBrains Mono',monospace}
.ai-empty{display:flex;flex-direction:column;align-items:center;justify-content:center;gap:var(--ai-grid-1);padding:var(--ai-grid-6);text-align:center;color:var(--text-secondary);background:var(--ai-glass-bg);border:1px dashed var(--ai-glass-border);border-radius:var(--ai-grid-2)}
.ai-empty-hint{font-size:12px;opacity:.75}
</style>
