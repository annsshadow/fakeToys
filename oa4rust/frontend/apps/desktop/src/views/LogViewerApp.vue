<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="crud-view ai-page-b5" data-testid="log-viewer-page">
    <section role="region" aria-label="页面标题与刷新">
      <div class="view-header glass-card ai-page-b5">
        <p class="ai-gradient-text b5-title b5-subtitle">日志查看器</p>
        <button class="btn-refresh" @click="loadData">🔄 刷新</button>
      </div>
    </section>
    <section role="region" aria-label="日志筛选">
      <div class="content-panel glass-card">
        <div class="toolbar">
          <input v-model="search" placeholder="搜索应用 / 操作 / 成员..." class="search-input" />
        </div>
      </div>
    </section>
    <section role="region" aria-label="日志结果">
      <div class="content-panel glass-card">
        <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
        <div v-if="loading" class="loading-state"><div class="skel" v-for="i in 8" :key="i"></div></div>
        <ListLoadError v-else-if="items.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
        <div v-else-if="items.length === 0" class="empty-state"><div class="empty-icon">📜</div><p>暂无日志</p></div>
        <table v-else class="data-table">
          <thead><tr><th>应用</th><th>操作</th><th>级别</th><th>成员</th><th>IP</th><th>详情</th></tr></thead>
          <tbody>
            <tr v-for="item in filtered" :key="item.id">
              <td class="mono">{{ item.app_id||'—' }}</td>
              <td>{{ item.operation_type||'—' }}</td>
              <td class="mono">{{ item.operation_level||'—' }}</td>
              <td class="mono">{{ item.person_id||'—' }}</td>
              <td class="mono">{{ item.ip_address||'—' }}</td>
              <td class="val-cell">{{ item.operation_detail||'—' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
  </div>
</template>
<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { liveQueryItems } from './liveQueryItems'

interface Item {
  id: string
  app_id?: string
  category_id?: string
  doc_id?: string
  person_id?: string
  operation_level?: string
  operation_type?: string
  operation_detail?: string
  ip_address?: string
}

const listEp = '/api/log/list'
const qk = ['LogViewer', 'list']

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
      const list = (r?.data as { data?: unknown } | null | undefined)?.data ?? r?.data ?? []
      return Array.isArray(list) ? (list as Item[]) : []
    } finally {
      loading.value = false
    }
  },
})
const { loadError, reload } = useListError({
  isError,
  error,
  queryKey: qk,
  label: '日志查看器加载失败',
})

const filtered = computed(() =>
  search.value
    ? items.value.filter(
        (i) =>
          (i.app_id || '').toLowerCase().includes(search.value.toLowerCase()) ||
          (i.operation_type || '').toLowerCase().includes(search.value.toLowerCase()) ||
          (i.person_id || '').toLowerCase().includes(search.value.toLowerCase()),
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
.val-cell{max-width:320px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.mono{font-family:'Fira Code',monospace;font-size:12px;color:var(--color-secondary)}
.loading-state,.empty-state{padding:40px;text-align:center;color:var(--text-muted)}
.empty-icon{font-size:32px;margin-bottom:8px}
.skel{height:16px;background:var(--bg-elevated);border-radius:4px;margin-bottom:8px;animation:pulse 1.5s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:0.4}}
/* R300 B5: AI 令牌统一视觉，仅覆盖样式，不改变数据绑定与接口。 */
.ai-page-b5.ai-page-b5, .ai-page-b5 .ai-page-b5 {
  background: var(--ai-gradient-surface);
  border: 1px solid var(--ai-glass-border);
  box-shadow: var(--ai-shadow-2);
  border-radius: var(--ai-radius-lg, 12px);
}
.ai-page-b5 .b5-title {
  margin: 0 0 var(--ai-grid-2, 8px);
  font-size: 18px;
  font-weight: 700;
  background: var(--ai-gradient-text);
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
  letter-spacing: 0.02em;
}
.ai-page-b5 .glass-card {
  background: var(--ai-glass-bg);
  border-color: var(--ai-glass-border);
  backdrop-filter: var(--ai-glass-blur);
  transition: box-shadow var(--ai-motion-fast) var(--ai-ease-spring);
}
.ai-page-b5 .glass-card:hover { box-shadow: var(--ai-shadow-2); }
.ai-page-b5 .skel, .ai-page-b5 .skeleton {
  background: var(--ai-skeleton-base);
}

</style>
