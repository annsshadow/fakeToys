<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>  <div class="mod-view">
    <AdminPageHeader title="查询浏览器" subtitle="/api/query/assemble/surface/explorer/list — 查询资源浏览" />
    <AdminFormSection title="业务列表" description="原有操作入口与能力完整保留">
      <AdminToolbar v-model="search" search-placeholder="搜索视图 / 类型..." />

  <div class="crud-view modern-page ai-page-b5 ai-panel">
    <div class="view-header glass-card ai-page ai-panel">
      <button class="btn-refresh" @click="loadData">🔄 刷新</button>
    </div>
    <div class="content-panel glass-card">
      <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
      <div class="toolbar">
        <input v-model="search" placeholder="搜索视图 / 类型..." class="search-input" />
      </div>
      <div v-if="loading" class="loading-state"><div class="skel" v-for="i in 5" :key="i"></div></div>
      <ListLoadError v-else-if="items.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
      <div v-else-if="items.length === 0" class="empty-state"><div class="empty-icon">🔎</div><p>暂无查询视图</p></div>
      <table v-else class="data-table">
        <thead><tr><th>名称</th><th>类型</th><th>创建时间</th><th>视图 ID</th></tr></thead>
        <tbody>
          <tr v-for="item in filtered" :key="item.id">
            <td>{{ item.name||'—' }}</td>
            <td class="mono">{{ item.queryType||'—' }}</td>
            <td class="mono">{{ item.createTime||'—' }}</td>
            <td class="mono">{{ item.id||'—' }}</td>
          </tr>
        </tbody>
      </table>
    </div>
  </div>
    </AdminFormSection>
  </div>
</template>
<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, provide, ref } from 'vue'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import { ADMIN_HIDE_PAGE_TITLE, AdminFormSection, AdminPageHeader, AdminToolbar } from '../components/admin/'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { liveQueryItems } from './liveQueryItems'

interface Item {
  id: string
  name?: string
  queryType?: string
  createTime?: string
}

provide(ADMIN_HIDE_PAGE_TITLE, ref(true))

const listEp = '/api/query/assemble/surface/explorer/list'
const qk = ['QueryExplorer', 'list']

const search = ref('')
const items = liveQueryItems<Item>(() => data.value)
const loading = ref(false)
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
  label: '查询浏览器加载失败',
})

const filtered = computed(() =>
  search.value
    ? items.value.filter(
        (i) =>
          (i.name || '').toLowerCase().includes(search.value.toLowerCase()) ||
          (i.queryType || '').toLowerCase().includes(search.value.toLowerCase()),
      )
    : items.value,
)

function loadData() {
  reload()
}
</script>
<style scoped>
.crud-view{display:flex;flex-direction:column;gap:16px;height:100%}
.view-header{display:flex;align-items:flex-start;justify-content:space-between;padding:16px 24px}
.view-header h1{font-family: var(--font-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:20px;color:var(--color-primary);margin:0 0 4px;text-shadow:0 0 15px var(--color-primary-glow)}
.subtitle{font-size:12px;color:var(--text-muted);margin:0}
.btn-refresh{padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);cursor:pointer}
.content-panel{padding:16px}
.toolbar{display:flex;gap:8px;margin-bottom:16px}
.search-input{flex:1;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary);outline:none}
.data-table{width:100%;border-collapse:collapse}
.data-table th,.data-table td{padding:10px 12px;text-align:left;border-bottom:1px solid var(--border-color)}
.data-table th{color:var(--text-muted);font-weight:600;font-size:12px;text-transform:uppercase}
.data-table tr:hover{background:var(--bg-hover)}
.mono{font-family:'Fira Code',monospace;font-size:12px;color:var(--color-secondary)}
.loading-state,.empty-state{padding:40px;text-align:center;color:var(--text-muted)}
.empty-icon{font-size:32px;margin-bottom:8px}
.skel{height:16px;background:var(--bg-elevated);border-radius:4px;margin-bottom:8px;animation:pulse 1.5s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:0.4}}

/* R306-B AI 令牌深度消费：玻璃 / 渐变 / 8px 栅格 / 骨架 / 微交互 */
.crud-view{display:flex;flex-direction:column;gap:var(--ai-grid-2);height:100%}
.view-header{background:var(--ai-gradient-surface);border:1px solid var(--ai-glass-border);border-radius:var(--radius-lg)}
.content-panel{background:var(--ai-glass-bg);backdrop-filter:var(--ai-glass-blur);-webkit-backdrop-filter:var(--ai-glass-blur);border:1px solid var(--ai-glass-border)}
.btn-refresh{background:var(--ai-gradient-brand);color:#fff;border:none}
.skel{background:var(--ai-skeleton-base);background-image:linear-gradient(90deg,transparent,var(--ai-skeleton-shine),transparent);background-size:200% 100%;animation:ai-shimmer var(--ai-motion-normal) linear infinite}
@keyframes ai-shimmer{0%{background-position:200% 0}100%{background-position:-200% 0}}
.ai-spring{transition:all var(--ai-motion-fast) var(--ai-ease-spring)}
</style>
