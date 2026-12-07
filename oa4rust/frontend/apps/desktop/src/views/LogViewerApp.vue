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
          <label for="log-date-from">起始</label>
          <input id="log-date-from" v-model="dateFrom" type="date" class="date-input" aria-label="日志起始日期" />
          <label for="log-date-to">截止</label>
          <input id="log-date-to" v-model="dateTo" type="date" class="date-input" aria-label="日志截止日期" />
          <label for="log-level">级别</label>
          <select id="log-level" v-model="levelFilter" class="level-select" aria-label="按级别筛选日志">
            <option value="">全部级别</option>
            <option v-for="lv in levelOptions" :key="lv" :value="lv">{{ lv }}</option>
          </select>
          <button type="button" class="btn-sm" @click="exportCsv" data-testid="log-export-csv">导出 CSV</button>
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
            <tr v-for="item in paged" :key="item.id">
              <td class="mono">{{ item.app_id||'—' }}</td>
              <td>{{ item.operation_type||'—' }}</td>
              <td class="mono">{{ item.operation_level||'—' }}</td>
              <td class="mono">{{ item.person_id||'—' }}</td>
              <td class="mono">{{ item.ip_address||'—' }}</td>
              <td class="val-cell">{{ item.operation_detail||'—' }}</td>
            </tr>
          </tbody>
        </table>
        <nav v-if="!loading && items.length > 0" class="log-pagination" aria-label="日志分页">
          <button type="button" class="btn-sm" :disabled="page <= 1" @click="prevPage">上一页</button>
          <span>第 {{ page }} / {{ totalPages }} 页 · 共 {{ filtered.length }} 条</span>
          <button type="button" class="btn-sm" :disabled="page >= totalPages" @click="nextPage">下一页</button>
          <label for="log-page-size">每页</label>
          <select id="log-page-size" v-model.number="pageSize" @change="onPageSizeChange">
            <option :value="10">10</option>
            <option :value="20">20</option>
            <option :value="50">50</option>
          </select>
        </nav>
      </div>
    </section>
  </div>
</template>
<script setup lang="ts">
import { api } from '@oa4rust/sdk'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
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
  // R55 十真列之一：create_time 由 /api/log/list 原样返回，只读消费用于时间范围筛选与 CSV 导出。
  create_time?: string
}

const listEp = '/api/log/list'
const qk = ['LogViewer', 'list']

const search = ref('')
const dateFrom = ref('')
const dateTo = ref('')
const levelFilter = ref('')
const page = ref(1)
const pageSize = ref(20)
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

const filtered = computed(() => {
  const kw = search.value.trim().toLowerCase()
  let rows = items.value
  if (kw) {
    rows = rows.filter(
      (i) =>
        (i.app_id || '').toLowerCase().includes(kw) ||
        (i.operation_type || '').toLowerCase().includes(kw) ||
        (i.person_id || '').toLowerCase().includes(kw),
    )
  }
  if (levelFilter.value) {
    rows = rows.filter((i) => (i.operation_level || '') === levelFilter.value)
  }
  if (dateFrom.value) {
    rows = rows.filter((i) => String(i.create_time ?? '').slice(0, 10) >= dateFrom.value)
  }
  if (dateTo.value) {
    rows = rows.filter((i) => String(i.create_time ?? '').slice(0, 10) <= dateTo.value)
  }
  return rows
})
const levelOptions = computed(() => {
  const set = new Set<string>()
  for (const row of items.value) {
    const lv = String(row.operation_level ?? '').trim()
    if (lv) set.add(lv)
  }
  return Array.from(set).sort()
})
const paged = computed(() => {
  const start = (page.value - 1) * pageSize.value
  return filtered.value.slice(start, start + pageSize.value)
})
const totalPages = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize.value)))
watch(filtered, () => { page.value = 1 })
function prevPage(): void { if (page.value > 1) page.value -= 1 }
function nextPage(): void { if (page.value < totalPages.value) page.value += 1 }
function onPageSizeChange(): void { page.value = 1 }

function loadData() {
  reload()
}
// R5 只读导出：CSV 表头用 x_cms_log 真字段真名，追加 BOM 兼容表格软件；纯前端 Blob 下载，零写端点。
const CSV_COLUMNS: ReadonlyArray<readonly [string, keyof Item]> = [
  ['id', 'id'],
  ['app_id', 'app_id'],
  ['operation_type', 'operation_type'],
  ['operation_level', 'operation_level'],
  ['operation_detail', 'operation_detail'],
  ['person_id', 'person_id'],
  ['ip_address', 'ip_address'],
  ['create_time', 'create_time'],
]
function csvCell(v: unknown): string {
  const s = v == null ? '' : String(v)
  return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s
}
function exportCsv(): void {
  const header = CSV_COLUMNS.map(([name]) => name).join(',')
  const body = filtered.value.map((row) => CSV_COLUMNS.map(([, key]) => csvCell(row[key])).join(','))
  const blob = new Blob(['\uFEFF' + [header, ...body].join('\n')], { type: 'text/csv;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url
  a.download = 'log-export.csv'
  a.click()
  URL.revokeObjectURL(url)
}
</script>
<style scoped>
.crud-view{display:flex;flex-direction:column;gap:16px;height:100%}
.view-header{display:flex;align-items:flex-start;justify-content:space-between;padding:16px 24px}
/* H12：移除无对应模板节点的 .view-header h1 / .subtitle 死代码（曾引用未落地的色值令牌），有效令牌规则逐字保留。 */
.date-input,.level-select{padding:8px 10px;border-radius:var(--radius-md);border:1px solid var(--border-color);background:var(--bg-elevated);color:var(--text-primary)}
.log-pagination{display:flex;align-items:center;gap:10px;margin-top:12px;font-size:12px;color:var(--text-muted)}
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
