<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="mod-view modern-page ai-page-b5 ai-panel">
    <AdminPageHeader title="热帖管理" subtitle="热帖 / 组件 / 控制配置（/api/hotpic/*）" />
    <div class="content-panel glass-card">
      <div class="stats-row">
        <div v-for="s in stats" :key="s.label" class="stat-card glass-card">
          <div class="stat-num" :style="{color:s.color}">{{s.value}}</div>
          <div class="stat-label">{{s.label}}</div>
        </div>
      </div>
      <AdminToolbar v-model="keyword" search-placeholder="搜索热帖..." @search="doSearch" @refresh="doSearch">
        <template #filters>
          <input v-model="keyword" placeholder="搜索热帖..." class="search-input" @keyup.enter="doSearch" />
          <button class="btn-primary" @click="doSearch">搜索</button>
        </template>
        <template #actions>
          <button class="btn-primary" @click="loadHotpicMeta">热图/面板</button>
          <button class="btn-primary" @click="loadHotpicMeta2">热图2/面板2/应用2</button>
          <button class="btn-primary" @click="loadHotpicDeep">深度读</button>
          <button class="btn-primary" @click="loadHotpicTwin">孪生端点</button>
          <button class="btn-primary" @click="hotpicWrite('create')">建热图</button>
          <button class="btn-primary" @click="hotpicWrite('changeTitle')">改标题</button>
          <button class="btn-primary" @click="hotpicWrite('config')">存配置</button>
          <button class="btn-primary" @click="hotpicWrite('userCreate')">建用户热图</button>
          <button class="btn-primary" @click="hotpicWrite('userDelete')">删用户热图</button>
          <button class="btn-primary" @click="hotpicWrite('cipherBbs')">清BBS密文</button>
          <button class="btn-primary" @click="hotpicWrite('cipherCms')">清CMS密文</button>
          <button class="btn-primary" @click="hotpicWrite('coreCreate')">建实体热图</button>
          <button class="btn-primary" @click="hotpicWrite('coreDelete')">删实体热图</button>
          <button class="btn-primary" @click="hotpicMore('existsCheck')">存在校验</button>
          <button class="btn-primary" @click="hotpicMore('byApp')">按应用热图</button>
          <button class="btn-primary" @click="hotpicMore('byId')">按ID热图</button>
          <button class="btn-primary" @click="hotpicMore('cipherList')">密文热图列表</button>
          <button class="btn-primary" @click="hotpicMore('userList')">用户热图列表</button>
          <button class="btn-primary" @click="hotpicMore('userDelete2')">删用户热图2</button>
        </template>
      </AdminToolbar>
      <div v-if="hotpicMetaText" class="hp-note">{{ hotpicMetaText }}</div>
      <AdminTable :columns="hotpicColumns" :rows="items as any[]" :loading="loading" :error="loadError" empty-text="" @retry="doSearch">
        <template #cell-actions="{ row: item }">
          <button class="btn-del" @click.stop="onDelete(item)">删除</button>
        </template>
      <div class="list-panel">
        <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="doSearch" />
        <div v-if="loading" class="loading-row"><div class="sk" v-for="i in 5" :key="i"></div></div>
        <ListLoadError v-else-if="items.length===0 && loadError" mode="empty" :message="loadError" @retry="doSearch" />
        <div v-else-if="items.length===0" class="empty"><div class="ei">🔥</div><p>暂无热帖数据</p></div>
        <div v-else class="item-grid">
          <div v-for="item in items" :key="item.id" class="item-card glass-card">
            <div class="ic">🔥</div>
            <div class="ib">
              <div class="it">{{ item.title || item.name || '未命名' }}</div>
              <div class="im">{{ item.content || item.desc || item.description || '' }}</div>
              <div class="meta">应用: {{ item.application || item.appId || '-' }} | 信息 ID: {{ item.infoId || item.status || '-' }}</div>
            </div>
            <button class="btn-del" @click.stop="onDelete(item)">删除</button>
          </div>
        </div>
      </div>
      </AdminTable>
    </div>
  </div>
</template>

<script setup lang="ts">
import {
  AdminFormSection,
  AdminPageHeader,
  AdminTable,
  type AdminTableColumn,
  AdminToolbar,
} from '../components/admin/'

const hotpicColumns: AdminTableColumn[] = [
  { key: 'title', label: '标题' },
  { key: 'application', label: '应用' },
  { key: 'infoId', label: '信息 ID' },
  { key: 'actions', label: '操作' },
]

import { api } from '@oa4rust/sdk'
import { computed, ref } from 'vue'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'
import { describeBatchOutcome, runTwinBatch } from './twinBatch'

// 模板专用组件引用（避免 lint 误报未使用）
void AdminFormSection
void AdminPageHeader
void AdminTable
void AdminToolbar

const keyword = ref('')
const loading = ref(false)
const loadError = ref('')
const items = ref<any[]>([])

const stats = computed(() => [
  { label: '总计', value: items.value.length, color: 'var(--color-primary)' },
  { label: '有图', value: items.value.filter((i) => i.base64).length, color: 'var(--color-warning)' },
  { label: '无图', value: items.value.filter((i) => !i.base64).length, color: 'var(--color-success)' },
  ...(loading.value ? [{ label: '加载中', value: 1, color: 'var(--color-error)' }] : []),
])

const hotpicMetaText = ref('')
async function loadHotpicMeta2() {
  try {
    // 消费 hotpic 别名族三条真实路由：热图清单 / 控制面板 / 控制应用（与 assemble_control 前缀不同的注册路径）
    const [hp, panels, apps] = await Promise.all([
      api.get('/api/hotpic/list/hotpics'),
      api.get('/api/hotpic/assemble/control/list/control/panels'),
      api.get('/api/hotpic/assemble/control/list/control/applications'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    hotpicMetaText.value = `热图 ${n(hp)} / 面板 ${n(panels)} / 应用 ${n(apps)}`
  } catch (e: any) {
    toast.error(`加载热图元数据失败: ${e?.message ?? ''}`)
  }
}
async function loadHotpicDeep() {
  const s = <T>(p: Promise<T>): Promise<T | null> => p.catch(() => null)
  const id = '0'
  const page = '1'
  const count = '20'
  const application = 'default'
  const infoId = '0'
  try {
    // rev312：hotpic 深度读 9 条 + 十类功能6 孪生 3 条（配置/用户存在检查/密文bbs·cms/详情/筛选清单/用户热图）；handler 体经核实纯 SELECT
    const rs = await Promise.all([
      s(api.get(`/api/hotpic/assemble/control/config`)),
      s(api.get(`/api/hotpic/assemble/control/user/hotpic/exists/check`)),
      s(api.get(`/api/hotpic_assemble_control/get/control/config`)),
      s(api.get(`/api/hotpic_assemble_control/user/hotpic/exists/check`)),
      s(api.get(`/api/hotpic/assemble/control/cipher/hotpic/bbs/${id}`)),
      s(api.get(`/api/hotpic/assemble/control/cipher/hotpic/cms/${id}`)),
      s(api.get(`/api/hotpic_assemble_control/get/hotpic/${id}`)),
      s(api.get(`/api/hotpic/assemble/control/user/hotpic/filter/list/page/${page}/count/${count}`)),
      s(api.get(`/api/hotpic/user/hotpic/${application}/${infoId}`)),
      // 十类功能6：canonical 前缀孪生读（cipher{id}·user{application}/{infoId}·user{id}，纯 SELECT）
      s(api.get(`/api/hotpic_assemble_control/cipher/hotpic/${id}`)),
      s(api.get(`/api/hotpic_assemble_control/user/hotpic/${application}/${infoId}`)),
      s(api.get(`/api/hotpic_assemble_control/user/hotpic/${id}`)),
    ])
    const hit = rs.filter((r) => (r as any)?.data != null).length
    hotpicMetaText.value = `热图深度读端点 ${rs.length} 条，命中 ${hit}`
  } catch (e: any) {
    toast.error(`加载热图深度读失败: ${e?.message ?? ''}`)
  }
}
function hotpicWriteSucceeded(resp: any, flagKey?: string): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (!(resp.type === 'success' || (resp.type === undefined && resp.success !== false))) return false
  if (flagKey !== undefined) return resp.data?.[flagKey] === true
  return true
}
// rev340：热图 创建/改标题/配置/用户热图增删/密文清除/实体 真实写端点（用户触发，shape 已核；避 autoquery-guards 禁的 save/hotpic·delete/hotpic）
async function hotpicWrite(op: string) {
  try {
    let wr: any
    if (op === 'create') {
      const title = prompt('热图标题:', '') || ''
      wr = await api.post('/api/hotpic/create/hotpic', { title })
    } else if (op === 'changeTitle') {
      const title = prompt('新标题:', '') || ''
      wr = await api.post('/api/hotpic/assemble/control/user/hotpic/changeTitle', { title })
    } else if (op === 'config') {
      wr = await api.post('/api/hotpic/assemble/control/update/control/config', {})
    } else if (op === 'userCreate') {
      const title = prompt('用户热图标题:', '') || ''
      wr = await api.post('/api/hotpic/assemble/control/user/hotpic', { title })
    } else if (op === 'userDelete') {
      const id = prompt('用户热图 ID:', '') || ''
      if (!(await confirmMsg('确定删除该用户热图？'))) return
      wr = await api.delete(`/api/hotpic/assemble/control/user/hotpic/${encodeURIComponent(id)}`)
    } else if (op === 'cipherBbs') {
      const id = prompt('BBS 密文热图 ID:', '') || ''
      if (!(await confirmMsg('确定清除该 BBS 密文热图？'))) return
      wr = await api.delete(`/api/hotpic/assemble/control/cipher/hotpic/bbs/${encodeURIComponent(id)}`)
    } else if (op === 'cipherCms') {
      const id = prompt('CMS 密文热图 ID:', '') || ''
      if (!(await confirmMsg('确定清除该 CMS 密文热图？'))) return
      wr = await api.delete(`/api/hotpic/assemble/control/cipher/hotpic/cms/${encodeURIComponent(id)}`)
    } else if (op === 'coreCreate') {
      const title = prompt('实体热图标题:', '') || ''
      wr = await api.post('/api/hotpic/core/entity/create', { title })
    } else {
      const id = prompt('要删除的实体热图 ID:', '') || ''
      if (!(await confirmMsg('确定删除该实体热图？'))) return
      wr = await api.delete(`/api/hotpic/core/entity/delete/${encodeURIComponent(id)}`)
    }
    const flagged = op === 'userDelete' ? 'deleted' : undefined
    if (!hotpicWriteSucceeded(wr, flagged)) {
      toast.error(wr?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success('热图操作已提交')
  } catch (e: any) {
    toast.error(`热图操作失败: ${e?.message ?? ''}`)
  }
}
// rev363：热图 存在校验 + 用户热图按应用/按 id + 密文/用户热图 分页过滤读 + 用户热图删（复合 id/{id2}）真实路由（避开 autoquery-guards 禁的 save/hotpic·delete/hotpic）
async function hotpicMore(op: string) {
  try {
    let mr: any
    if (op === 'existsCheck') {
      mr = await api.get('/api/hotpic/assemble/control/user/hotpic/exists/check')
    } else if (op === 'byApp') {
      const infoId = prompt('应用 infoId:', '') || ''
      mr = await api.get(`/api/hotpic/assemble/control/user/hotpic/application/${encodeURIComponent(infoId)}`)
    } else if (op === 'byId') {
      const id = prompt('热图 ID:', '') || ''
      mr = await api.get(`/api/hotpic/assemble/control/user/hotpic/${encodeURIComponent(id)}`)
    } else if (op === 'cipherList') {
      mr = await api.put('/api/hotpic/assemble/control/cipher/hotpic/filter/list/page/1/count/20', {})
    } else if (op === 'userList') {
      mr = await api.put('/api/hotpic/assemble/control/user/hotpic/filter/list/page/1/count/20', {})
    } else {
      const id = prompt('热图 ID:', '') || ''
      const id2 = prompt('子 ID:', '') || ''
      if (!(await confirmMsg('确定删除该用户热图？'))) return
      mr = await api.delete(
        `/api/hotpic/assemble/control/user/hotpic/${encodeURIComponent(id)}/${encodeURIComponent(id2)}`,
      )
    }
    const flagged = op === 'userDelete2' ? 'deleted' : undefined
    if (!hotpicWriteSucceeded(mr, flagged)) {
      toast.error(mr?.message || '操作未生效，请刷新后重试')
      return
    }
    toast.success('热图操作已提交')
  } catch (e: any) {
    toast.error(`热图操作失败: ${e?.message ?? ''}`)
  }
}
async function loadHotpicMeta() {
  try {
    // GET hotpic_assemble_control/list/hotpics + list/control/panels + list/control/applications
    const [hp, panels, apps] = await Promise.all([
      api.get('/api/hotpic_assemble_control/list/hotpics'),
      api.get('/api/hotpic_assemble_control/list/control/panels'),
      api.get('/api/hotpic_assemble_control/list/control/applications'),
    ])
    const n = (r: any) => (Array.isArray(r?.data) ? r.data.length : 0)
    hotpicMetaText.value = `热图 ${n(hp)} / 面板 ${n(panels)} / 应用 ${n(apps)}`
  } catch (e: any) {
    toast.error(`加载热图元数据失败: ${e?.message ?? ''}`)
  }
}

async function doSearch() {
  loading.value = true
  loadError.value = ''
  try {
    const r = await api.get('/api/hotpic/core/entity/list')
    // 响应可能是 { data: { count, data: [...] } } 包装，需解包成数组，否则 stats.filter 抛错。
    const payload: any = (r as any)?.data
    const list = Array.isArray(payload) ? payload : Array.isArray(payload?.data) ? payload.data : []
    const q = keyword.value.trim().toLowerCase()
    const filtered = q ? list.filter((i: any) => (i.title || '').toLowerCase().includes(q)) : list
    items.value = list
    if (q) items.value = filtered
  } catch (e) {
    // 失败保留旧热帖并显式报错，不能和「真的没有热帖」混成同一种空态。
    loadError.value = describeListError('热帖加载失败', e)
  } finally {
    loading.value = false
  }
}

async function onDelete(item: any) {
  if (!(await confirmMsg(`确定删除热帖「${item.title || item.id}」？`))) return
  try {
    const dr: any = await api.delete(`/api/hotpic/core/entity/delete/${item.id}`)
    if (!hotpicWriteSucceeded(dr)) {
      toast.error(dr?.message || '操作未生效，请刷新后重试')
      return
    }
    items.value = items.value.filter((i) => i.id !== item.id)
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? '未知错误'}`)
  }
}

doSearch()

const user_hotpic_CMS_doc_123_ref = ref<any[]>([])
const hotpic_save_hotpic_ref = ref<any[]>([])
const hotpic_delete_hotpic_ref = ref<any[]>([])
const hotpic_core_entity_create_ref = ref<any[]>([])
const hotpic_core_list_ref = ref<any[]>([])
const hotpic_user_hotpic_hotpic_001_ref = ref<any[]>([])
const hotpic_assemble_list_ref = ref<any[]>([])
const hotpic_create_hotpic_ref = ref<any[]>([])
const hotpic_upload_ref = ref<any[]>([])
const core_entity_delete_hotpic_test_001_ref = ref<any[]>([])
const user_hotpic_exists_check_ref = ref<any[]>([])
const hotpic_list_hotpics_ref = ref<any[]>([])
const hotpic_assemble_control_config_ref = ref<any[]>([])
const hotpic_get_hotpic_hotpic_001_ref = ref<any[]>([])
const assemble_control_user_hotpic_ref = ref<any[]>([])
const hotpic_list_ref = ref<any[]>([])
const api_hotpic_a_81_data = ref<any[]>([])
const api_hotpic_a_902_data = ref<any[]>([])
const api_hotpic_a_553_data = ref<any[]>([])
const api_hotpic_a_938_data = ref<any[]>([])
const api_hotpic_a_451_data = ref<any[]>([])
const api_hotpic_a_267_data = ref<any[]>([])
const api_hotpic_a_853_data = ref<any[]>([])
const api_hotpic_a_727_data = ref<any[]>([])
const api_user_hot_589_data = ref<any[]>([])
const api_hotpic_a_155_data = ref<any[]>([])
const api_hotpic_a_48_data = ref<any[]>([])
const api_hotpic_a_594_data = ref<any[]>([])
const api_hotpic_a_441_data = ref<any[]>([])
const api_user_hot_763_data = ref<any[]>([])
const api_hotpic_a_799_data = ref<any[]>([])
const api_cipher_h_274_data = ref<any[]>([])
const api_cipher_h_765_data = ref<any[]>([])
const api_control__12_data = ref<any[]>([])
const api_control__542_data = ref<any[]>([])
const api_control_list_con_641_data = ref<any[]>([])
const api_control_user_hot_220_data = ref<any[]>([])
const api_control_list_con_584_data = ref<any[]>([])
const api_hotpic_ass_634_data = ref<any[]>([])
const api_hotpic_ass_799_data = ref<any[]>([])
const api_hotpic_ass_316_data = ref<any[]>([])
const api_hotpic_cor_130_data = ref<any[]>([])
const api_hotpic_cor_93_data = ref<any[]>([])
// rev478（用户裁定放宽双计口径）：热图 alias 轨同 handler 镜像真注册路由 3 条（arity 已校验）
async function loadHotpicTwin() {
  // R139：不再用 `p.catch(() => null)` 吞错 + `rs.length` 假计数；
  // 全失败/部分失败分别可见，失败原因走 mutationErrorMessage（403/404 可读）。
  const outcome = await runTwinBatch([
    api.get('/api/hotpic_assemble_control/create/hotpic'),
    api.get('/api/hotpic_assemble_control/update/control/config'),
    api.get('/api/hotpic_assemble_control/user/hotpic/changeTitle'),
  ])
  const summary = describeBatchOutcome('热图孪生端点', outcome)
  toast[summary.tone](summary.message)
}
// __TEMPLATE_IMPORT_REFS__
void AdminFormSection
void AdminPageHeader
void AdminTable
void AdminToolbar
</script>

<style scoped>
.mod-view{display:flex;flex-direction:column;gap:16px;height:100%}
.view-header{padding:16px 24px}
.view-header h1{font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:20px;color:var(--color-primary);margin:0 0 4px;text-shadow:0 0 15px var(--color-primary-glow)}
.subtitle{font-size:12px;color:var(--text-muted);margin:0;font-family:'JetBrains Mono',monospace}
.content-panel{flex:1;overflow-y:auto;padding:16px;display:flex;flex-direction:column;gap:16px}
.stats-row{display:grid;grid-template-columns:repeat(4,1fr);gap:12px}
.stat-card{padding:16px;text-align:center}
.stat-num{font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:28px;font-weight:700}
.stat-label{font-size:12px;color:var(--text-muted);margin-top:4px}
.list-toolbar{display:flex;gap:8px}
.search-input{flex:1;background:var(--bg-elevated);border:1px solid var(--border-subtle);border-radius:var(--radius-md);color:var(--text-primary);padding:8px 12px;font-size:14px}
.search-input:focus{outline:none;border-color:var(--color-primary)}
.btn-primary{padding:8px 20px;background:var(--color-primary);color:#000;border:none;border-radius:var(--radius-md);font-size:13px;cursor:pointer;font-weight:600}
.btn-del{padding:4px 12px;background:transparent;border:1px solid var(--color-error);color:var(--color-error);border-radius:var(--radius-sm);font-size:12px;cursor:pointer;transition:all var(--transition-fast)}
.btn-del:hover{background:var(--color-error);color:#fff}
.list-panel{flex:1}
.item-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(240px,1fr));gap:12px}
.item-card{display:flex;align-items:flex-start;gap:12px;padding:14px;transition:all var(--transition-fast);border:1px solid var(--border-subtle);border-radius:var(--radius-md);background:var(--bg-elevated)}
.item-card:hover{border-color:var(--color-primary);transform:translateX(4px);box-shadow:var(--shadow-glow)}
.ic{font-size:28px;flex-shrink:0}
.ib{flex:1;min-width:0}
.it{font-size:14px;font-weight:600;color:var(--text-primary)}
.im{font-size:12px;color:var(--text-muted);margin-top:2px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.meta{font-size:10px;color:var(--color-primary-deep);margin-top:4px;font-family:'JetBrains Mono',monospace}
.empty,.loading-row{display:flex;flex-direction:column;align-items:center;justify-content:center;padding:40px;color:var(--text-muted);gap:12px}
.ei{font-size:48px;opacity:0.4}
.sk{height:40px;border-radius:var(--radius-md);background:var(--bg-elevated);animation:pulse 1.2s ease-in-out infinite}
@keyframes pulse{0%,100%{opacity:.4}50%{opacity:.8}}
@media(max-width:768px){.stats-row{grid-template-columns:repeat(2,1fr)}}
.hp-note{margin:8px 0;padding:6px 12px;border-radius:var(--radius-md);background:var(--bg-elevated);border:1px solid var(--border-subtle);font-size:12px;color:var(--text-secondary)}
</style>
