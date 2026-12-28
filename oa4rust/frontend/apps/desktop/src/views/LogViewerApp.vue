<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="crud-view page-shell" data-testid="log-viewer-page">
    <section role="region" aria-label="页面标题与刷新">
      <div class="view-header o2-card">
        <h1 class="o2-brand b5-title">日志查看器</h1>
        <button class="btn-refresh" @click="loadData">🔄 刷新</button>
      </div>
    </section>
    <section role="region" aria-label="日志筛选">
      <div class="content-panel o2-card">
        <div class="toolbar o2-searchbar">
          <span class="o2-searchbar__field">
            <label class="o2-searchbar__label" for="log-search">关键字</label>
            <input id="log-search" v-model="search" placeholder="搜索应用 / 操作 / 成员 / 详情…" class="search-input" aria-label="搜索日志" />
          </span>
          <span class="o2-searchbar__field o2-searchbar__field--compact">
            <label class="o2-searchbar__label" for="log-date-from">起始</label>
            <input id="log-date-from" v-model="dateFrom" type="date" class="date-input" aria-label="日志起始日期" />
          </span>
          <span class="o2-searchbar__field o2-searchbar__field--compact">
            <label class="o2-searchbar__label" for="log-date-to">截止</label>
            <input id="log-date-to" v-model="dateTo" type="date" class="date-input" aria-label="日志截止日期" />
          </span>
          <span class="o2-searchbar__field o2-searchbar__field--compact">
            <label class="o2-searchbar__label" for="log-level">级别</label>
            <select id="log-level" v-model="levelFilter" class="level-select" aria-label="按级别筛选日志">
              <option value="">全部级别</option>
              <option v-for="lv in levelOptions" :key="lv" :value="lv">{{ lv }}</option>
            </select>
          </span>
          <span class="o2-searchbar__actions">
            <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="exportCsv" data-testid="log-export-csv">导出 CSV</button>
          </span>
        </div>
      </div>
    </section>
    <section role="region" aria-label="日志结果">
      <div class="content-panel o2-card">
        <ListLoadError v-if="items.length > 0 && loadError" mode="banner" :message="loadError" @retry="reload" />
        <div v-if="loading" class="loading-state"><div class="skel" v-for="i in 8" :key="i"></div></div>
        <ListLoadError v-else-if="items.length === 0 && loadError" mode="empty" :message="loadError" @retry="reload" />
        <div v-else-if="items.length === 0" class="empty-state"><div class="empty-icon">📜</div><p>暂无日志</p></div>
        <div v-else-if="filtered.length === 0" class="empty-state" data-testid="log-empty-filtered"><div class="empty-icon">🔍</div><p>当前筛选条件下没有日志</p><p class="empty-hint">已加载 {{ items.length }} 条日志，均不满足当前筛选。</p><button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearFilters">清空筛选</button></div>
        <DataTable
          v-else
          :columns="columns"
          :rows="tableRows"
          :row-key="(row) => String(row.id ?? '')"
          :table-attrs="{ class: 'data-table' }"
        >
          <template #cell-create_time="{ row: item }"><span class="mono">{{ item.create_time ? formatBusinessDateTime(item.create_time) : '—' }}</span></template>
          <template #cell-app_id="{ row: item }"><span class="mono">{{ columnLabel(item.app_id, '未采集应用', '未关联应用') }}</span></template>
          <template #cell-operation_type="{ row: item }">{{ logOperationTypeText(item.operation_type) }}</template>
          <template #cell-operation_level="{ row: item }"><span class="mono">{{ item.operation_level||'—' }}</span></template>
          <template #cell-person_id="{ row: item }"><span class="mono">{{ item.person_id||'—' }}</span></template>
          <template #cell-ip_address="{ row: item }"><span class="mono">{{ columnLabel(item.ip_address, '未采集客户端 IP', 'IP 为空') }}</span></template>
          <template #cell-operation_detail="{ row: item }"><span class="val-cell" :class="{ 'val-unmapped': item.operation_detail && !isLogOperationMapped(item.operation_detail) }">{{ logOperationText(item.operation_detail) }}</span></template>
        </DataTable>
        <p v-if="!loading && items.length > 0" class="log-note">应用与 IP 列按服务端写入情况区分：字段缺失标注「未采集应用 / 未采集客户端 IP」，空串标注「未关联应用 / IP 为空」；未收录的操作原文按原样展示。导出的是当前筛选结果（跨页全部），不是当前页。</p>
        <nav v-if="!loading && items.length > 0" class="log-pagination" aria-label="日志分页">
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="page <= 1" @click="prevPage">上一页</button>
          <span>第 {{ page }} / {{ totalPages }} 页 · 共 {{ filtered.length }} 条</span>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="page >= totalPages" @click="nextPage">下一页</button>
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
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { DataTable } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { logService } from '../../../../packages/apis/src/domainFacades'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { useListError } from './listQuery'
import { liveQueryItems } from './liveQueryItems'
import { isLogOperationMapped, logOperationText, logOperationTypeText } from '../utils/logOperation'
import { formatBusinessDate, formatBusinessDateTime } from '../utils/date'
import { toCsv } from '../utils/csv'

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
  // R55 十真列之一：create_time 由 /log/list 原样返回，只读消费用于时间范围筛选与 CSV 导出。
  create_time?: string
}

// t75：三种状态必须分开显示，禁止用 || 把它们混成一个「—」：
//   字段缺失（老日志 / 写端未采集）→ absent；字段有值但为空 → empty；有值 → 原值。
function columnLabel(value: unknown, absent: string, empty: string): string {
  if (value === undefined || value === null) return absent
  const text = String(value).trim()
  return text === '' ? empty : text
}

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
      const r = (await logService.list()) as unknown as { data?: unknown }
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
    rows = rows.filter((i) => {
      const detail = String(i.operation_detail ?? '')
      const detailZh = detail ? logOperationText(detail) : ''
      return (
        (i.app_id || '').toLowerCase().includes(kw) ||
        (i.operation_type || '').toLowerCase().includes(kw) ||
        (i.person_id || '').toLowerCase().includes(kw) ||
        detail.toLowerCase().includes(kw) ||
        detailZh.toLowerCase().includes(kw)
      )
    })
  }
  if (levelFilter.value) {
    rows = rows.filter((i) => (i.operation_level || '') === levelFilter.value)
  }
  // 按业务日 YYYY-MM-DD 归一后再比较：create_time 可能是「YYYY-MM-DD HH:mm:ss」
  // 或带 T/斜杠的写法，直接 slice(0,10) 在斜杠日期上会与 <input type="date"> 的
  // 值错位；无法解析的行在设了日期筛选时一律排除。
  if (dateFrom.value) {
    rows = rows.filter((i) => {
      const key = formatBusinessDate(i.create_time)
      return key !== '' && key >= dateFrom.value
    })
  }
  if (dateTo.value) {
    rows = rows.filter((i) => {
      const key = formatBusinessDate(i.create_time)
      return key !== '' && key <= dateTo.value
    })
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
const columns: TableColumn[] = [
  { key: 'create_time', label: '时间' },
  { key: 'app_id', label: '应用' },
  { key: 'operation_type', label: '操作' },
  { key: 'operation_level', label: '级别' },
  { key: 'person_id', label: '成员' },
  { key: 'ip_address', label: 'IP' },
  { key: 'operation_detail', label: '详情（未收录原文按原样展示）' },
]
const tableRows = computed<Record<string, unknown>[]>(() => paged.value as unknown as Record<string, unknown>[])
const totalPages = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize.value)))
watch(filtered, () => { page.value = 1 })
function clearFilters(): void { search.value = ''; dateFrom.value = ''; dateTo.value = ''; levelFilter.value = ''; page.value = 1 }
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
function exportCsv(): void {
  // 共享 toCsv：RFC 4180 转义（含 \r）+ 公式注入防护 + BOM；CSV 仍是原始字段值，不走展示映射。
  const header = CSV_COLUMNS.map(([name]) => name)
  const body = filtered.value.map((row) => CSV_COLUMNS.map(([, key]) => row[key]))
  const blob = new Blob([toCsv([header, ...body], { bom: true })], { type: 'text/csv;charset=utf-8' })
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
.date-input,.level-select{padding:8px 10px;border-radius:var(--radius-md);border:1px solid var(--hairline);background:var(--surface-2);color:var(--ink)}
.log-pagination{display:flex;align-items:center;gap:10px;margin-top:12px;font-size:12px;color:var(--ink-muted)}
.btn-refresh{padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--hairline);background:var(--surface-2);color:var(--ink);cursor:pointer}
.btn-refresh:hover,.btn-refresh:focus-visible{border-color:var(--brand);color:var(--brand)}
.content-panel{padding:16px;overflow-x:auto}
.toolbar{margin-bottom:var(--space-4)}
.o2-searchbar__field--compact{flex:0 0 168px}
.toolbar .search-input,.toolbar .date-input,.toolbar .level-select{padding:0 var(--space-3)}
.search-input{flex:1;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--hairline);background:var(--surface-2);color:var(--ink);outline:none}
.search-input:focus-visible,.date-input:focus-visible,.level-select:focus-visible{border-color:var(--brand);outline:2px solid var(--brand);outline-offset:1px}
.val-cell{display:inline-block;max-width:320px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;vertical-align:bottom}
.val-unmapped{color:var(--ink-muted);font-size:12px}
.log-note{margin-top:8px;font-size:12px;color:var(--ink-muted)}
.mono{font-family:'Fira Code',monospace;font-size:12px;color:var(--ink-secondary)}
.loading-state,.empty-state{padding:40px;text-align:center;color:var(--ink-muted)}
.empty-icon{font-size:32px;margin-bottom:8px}
.empty-hint{margin:4px 0 12px;font-size:12px}
.skel{height:16px;background:var(--surface-2);border-radius:4px;margin-bottom:8px;animation:pulse 1.5s infinite}
@keyframes pulse{0%,100%{opacity:1}50%{opacity:0.4}}
/* R300 B5: AI 令牌统一视觉，仅覆盖样式，不改变数据绑定与接口。 */
.page-shell.page-shell, .page-shell .page-shell {
  background: var(--surface);
  border: 1px solid var(--hairline);
  box-shadow: var(--shadow-elev-2);
  border-radius: var(--radius-lg);
}
.page-shell .b5-title {
  margin: 0;
  font-size: 20px;
  font-weight: 700;
  color: var(--ink);
  letter-spacing: -0.01em;
}
.page-shell .o2-card {
  background: var(--surface);
  border-color: var(--hairline);
  backdrop-filter: none;
  transition: box-shadow var(--duration-fast) var(--ease-out);
}
.page-shell .o2-card:hover { box-shadow: var(--shadow-elev-2); }
.page-shell .skel, .page-shell .skeleton {
  background: var(--surface-2);
}

</style>
