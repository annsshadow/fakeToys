<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="mod-view recycle-view page-shell" data-testid="recycle-business-view">
    <div class="view-header o2-card recycle-header" data-testid="recycle-header">
      <h1 class="o2-brand">回收站</h1>
      <p class="subtitle">已删除项目的恢复与永久清理</p>
    </div>
    <div class="content-panel o2-card modern-section" data-testid="recycle-content">
      <section class="recycle-stats" data-testid="recycle-stats">
        <h2 class="section-title">回收概览</h2>
        <div class="stats-row">
          <div class="stat-card o2-card"><div class="stat-num">{{ allItems.length }}</div><div class="stat-label">回收项目</div></div>
          <div class="stat-card o2-card"><div class="stat-num" style="color:var(--color-error)">{{ allItems.filter(i=>i.deletedAt || i.deleteTime).length }}</div><div class="stat-label">已删除</div></div>
        </div>
      </section>
      <section class="recycle-toolbar" data-testid="recycle-toolbar">
        <h2 class="section-title">批量操作</h2>
        <div class="filter-bar">
          <input v-model="keyword" data-testid="recycle-keyword-filter" class="search-input" placeholder="搜索名称 / 标题..." />
          <select v-model="typeFilter" data-testid="recycle-type-filter" class="filter-select">
            <option value="all">全部类型</option>
            <option value="deleted">已删除</option>
            <option value="active">待恢复</option>
          </select>
          <button class="o2-btn o2-btn--ghost" @click="clearFilters">清除筛选</button>
          <span class="filter-count" data-testid="recycle-filter-count">显示 {{ items.length }} / {{ allItems.length }} 项</span>
        </div>
        <div class="toolbar">
          <button class="btn-primary" @click="loadItems">刷新列表</button>
          <button class="o2-btn o2-btn--ghost" data-testid="recycle-batch-resume" :disabled="selectedIds.length===0 || busy" @click="batchResume">批量恢复（{{ selectedIds.length }}）</button>
          <button class="btn-danger" data-testid="recycle-batch-delete" :disabled="selectedIds.length===0 || busy" @click="batchDelete">批量永久删除（{{ selectedIds.length }}）</button>
          <button class="btn-danger" :disabled="!hasItems || busy" @click="emptyRecycle">清空回收站</button>
        </div>
      </section>
      <section class="recycle-list" data-testid="recycle-list">
        <h2 class="section-title">回收项目</h2>
        <ListLoadError v-if="allItems.length > 0 && loadError" mode="banner" :message="loadError" @retry="loadItems" />
        <div v-if="loading" class="loading-row"><div class="sk" v-for="i in 5" :key="i"></div></div>
        <ListLoadError v-else-if="allItems.length===0 && loadError" mode="empty" :message="loadError" @retry="loadItems" />
        <div v-else-if="allItems.length===0" class="empty">
          <div class="ei">🗑️</div><p>回收站为空，暂无可恢复或清理的项目</p>
          <button class="empty-cta" data-testid="recycle-empty-cta" type="button" @click="loadItems">刷新查看最新回收项目</button>
        </div>
        <div v-else-if="items.length===0" class="empty">
          <div class="ei">🔎</div><p>没有符合当前筛选条件的回收项目</p>
          <button class="empty-cta" data-testid="recycle-empty-cta" type="button" @click="clearFilters">清除筛选条件</button>
        </div>
        <div v-else class="item-table">
          <div class="table-header">
            <span class="col-check"><input type="checkbox" data-testid="recycle-select-all" :checked="allVisibleSelected" @change="toggleSelectAll" /></span>
            <span class="col-name">名称</span>
            <span class="col-id">来源</span>
            <span class="col-date">删除时间</span>
            <span class="col-actions">操作</span>
          </div>
          <div v-for="item in items" :key="item.id" class="table-row o2-card" :data-reference-type="referenceTypeKey(item)">
            <span class="col-check"><input type="checkbox" :checked="selectedIds.includes(item.id)" @change="toggleSelect(item.id)" /></span>
            <span class="col-name">{{ item.name || item.title || item.fileName || '未命名项目' }}</span>
            <span class="col-id">{{ referenceTypeLabel(item) }}</span>
            <span class="col-date">{{ formatDate(item.deletedAt || item.deleteTime) }}</span>
            <span class="col-actions">
              <button class="o2-btn o2-btn--ghost o2-btn--sm" @click="resume(item)">恢复</button>
              <button class="btn-del" :disabled="busy" @click="permanentDelete(item)">永久删除</button>
            </span>
          </div>
        </div>
      </section>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { recycleService } from '../../../../packages/apis/src/domainFacades'
import { formatBusinessDateTime } from '../utils/date'
import { confirmMsg, toast } from '../utils/toast'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { describeListError, reloadListQueries } from './listQuery'

type RecycleItem = {
  id: string
  name?: string
  title?: string
  fileName?: string
  referenceType?: string
  deleted?: boolean
  deletedAt?: string
  deleteTime?: string
}

const RECYCLE_QUERY_KEY = ['recycle', 'list'] as const
const qc = useQueryClient()
const query = useQuery({
  queryKey: RECYCLE_QUERY_KEY,
  queryFn: async () => {
    const response = await recycleService.list()
    return (response?.data ?? []) as RecycleItem[]
  },
  staleTime: 10_000,
})
const allItems = computed(() => query.data.value ?? [])
const loading = computed(() => query.isLoading.value)
const loadError = computed(() =>
  query.isError.value ? describeListError('回收站加载失败', query.error.value) : '',
)
const busy = ref(false)
const keyword = ref('')
const typeFilter = ref('all')
const selectedIds = ref<string[]>([])

const hasItems = computed(() => allItems.value.length > 0)
// issue-629：全选只认可见行的实际 ID；筛选变化时清理不可见选择，批量操作目标与可见勾选一致。
const visibleIds = computed(() => items.value.map((i) => i.id))
const allVisibleSelected = computed(
  () => visibleIds.value.length > 0 && visibleIds.value.every((id) => selectedIds.value.includes(id)),
)

function itemType(item: RecycleItem): 'deleted' | 'active' {
  return item.deletedAt || item.deleteTime ? 'deleted' : 'active'
}
// issue-630：回收站接口只返回已删除行，能否恢复由删除时间判定，不再用「无删除时间」当作待恢复。
function isRestorable(item: RecycleItem): boolean {
  return Boolean(item.deletedAt || item.deleteTime)
}

// 来源列：后端 recycle/list 对文档域行固定回 referenceType='document'；文件域行回
// FILE_FILE.reference_type（DDL 默认 'file'，历史行可能为空）。空值只可能来自文件域，故回退「文件」；
// 其余未登记取值显示 —，不编造类型。注意：这里只决定「来源」显示。
// 来源列只显示对象类型，与已删除/待恢复状态无关；该状态由 itemType 按 deletedAt 判定，继续驱动 typeFilter 筛选。
const REFERENCE_TYPE_LABELS: Record<string, string> = { document: '文档', file: '文件' }

function referenceTypeKey(item: RecycleItem): string {
  return (item.referenceType ?? '').trim().toLowerCase() || 'file'
}

function referenceTypeLabel(item: RecycleItem): string {
  return REFERENCE_TYPE_LABELS[referenceTypeKey(item)] ?? '—'
}

// allItems 保留服务端原始回收项；items 仅为当前筛选视图，避免筛选后丢失未显示项目。
const items = computed(() => {
  const kw = keyword.value.trim().toLowerCase()
  return allItems.value.filter((item) => {
    const matchKeyword = !kw || [item.name, item.title, item.fileName].some((v) => (v ?? '').toLowerCase().includes(kw))
    const matchType = typeFilter.value === 'all' || itemType(item) === typeFilter.value
    // issue-630：待恢复态按行是否可恢复判定（回收站接口只返回已删除行），不再恒为空。
    const effectiveMatch = typeFilter.value === 'active' ? isRestorable(item) : matchType
    return matchKeyword && effectiveMatch
  })
})

// 筛选条件变化后，已隐藏的旧选择不得继续参与表头全选或批量提交。
watch(items, (visible) => {
  const ids = new Set(visible.map((i) => i.id))
  if (selectedIds.value.some((id) => !ids.has(id))) {
    selectedIds.value = selectedIds.value.filter((id) => ids.has(id))
  }
})

function clearFilters() {
  keyword.value = ''
  typeFilter.value = 'all'
  selectedIds.value = []
}

function toggleSelect(id: string) {
  selectedIds.value = selectedIds.value.includes(id)
    ? selectedIds.value.filter((x) => x !== id)
    : [...selectedIds.value, id]
}

function toggleSelectAll() {
  const visible = items.value.map((i) => i.id)
  if (visible.length === 0) return
  const allSelected = visible.every((id) => selectedIds.value.includes(id))
  selectedIds.value = allSelected ? selectedIds.value.filter((id) => !visible.includes(id)) : [...new Set([...selectedIds.value, ...visible])]
}

async function loadItems() {
  await reloadListQueries(qc, RECYCLE_QUERY_KEY)
  selectedIds.value = []
}

function recycleWriteSucceeded(resp: any, flagKey?: string): boolean {
  if (!resp || typeof resp !== 'object') return false
  if (resp.type === 'error' || resp.success === false) return false
  if (flagKey !== undefined) return (resp.data?.[flagKey] ?? resp[flagKey]) === true
  return true
}

async function resume(item: RecycleItem) {
  try {
    const r: any = await recycleService.resume(item.id)
    if (!recycleWriteSucceeded(r, 'resumed')) {
      toast.error(r?.message || '操作未生效，请刷新后重试')
      return
    }
    await loadItems()
    selectedIds.value = selectedIds.value.filter((id) => id !== item.id)
  } catch (e: any) {
    toast.error(`恢复失败: ${e?.message ?? ''}`)
  }
}

async function permanentDelete(item: RecycleItem) {
  if (busy.value) return
  busy.value = true
  try {
    if (!(await confirmMsg(`确定永久删除「${item.name || item.id}」？此操作不可恢复。`))) return
    const r: any = await recycleService.permanentDelete(item.id)
    if (!recycleWriteSucceeded(r, 'deleted')) {
      toast.error(r?.message || '操作未生效，请刷新后重试')
      return
    }
    await loadItems()
    selectedIds.value = selectedIds.value.filter((id) => id !== item.id)
  } catch (e: any) {
    toast.error(`删除失败: ${e?.message ?? ''}`)
  } finally {
    busy.value = false
  }
}

async function batchResume() {
  if (busy.value || selectedIds.value.length === 0) return
  if (!(await confirmMsg(`确定恢复选中的 ${selectedIds.value.length} 个项目？`))) return
  busy.value = true
  try {
    const ids = [...selectedIds.value]
    const results = await Promise.allSettled(ids.map((id) => recycleService.resume(id)))
    const succeededIds: string[] = []
    const failedMessages: string[] = []
    results.forEach((r, idx) => {
      if (r.status === 'fulfilled' && recycleWriteSucceeded(r.value, 'resumed')) succeededIds.push(ids[idx])
      else
        failedMessages.push(
          r.status === 'fulfilled'
            ? (r.value as any)?.message || '操作未生效'
            : (r.reason as any)?.message || '请求失败',
        )
    })
    const ok = succeededIds.length
    if (ok > 0) await loadItems()
    selectedIds.value = ids.filter((id) => !succeededIds.includes(id))
    if (ok > 0) toast.success(`已恢复 ${ok} 个项目${ok < ids.length ? `，${ids.length - ok} 个失败` : ''}`)
    if (failedMessages.length > 0) toast.error(failedMessages.join('；'))
  } catch (e: any) {
    toast.error(`批量恢复失败: ${e?.message ?? ''}`)
  } finally {
    busy.value = false
  }
}

async function batchDelete() {
  if (busy.value || selectedIds.value.length === 0) return
  if (!(await confirmMsg(`确定永久删除选中的 ${selectedIds.value.length} 个项目？此操作不可恢复。`))) return
  busy.value = true
  try {
    const ids = [...selectedIds.value]
    const results = await Promise.allSettled(ids.map((id) => recycleService.permanentDelete(id)))
    const succeededIds: string[] = []
    const failedMessages: string[] = []
    results.forEach((r, idx) => {
      if (r.status === 'fulfilled' && recycleWriteSucceeded(r.value, 'deleted')) succeededIds.push(ids[idx])
      else
        failedMessages.push(
          r.status === 'fulfilled'
            ? (r.value as any)?.message || '操作未生效'
            : (r.reason as any)?.message || '请求失败',
        )
    })
    const ok = succeededIds.length
    if (ok > 0) await loadItems()
    selectedIds.value = ids.filter((id) => !succeededIds.includes(id))
    if (ok > 0) toast.success(`已永久删除 ${ok} 个项目${ok < ids.length ? `，${ids.length - ok} 个失败` : ''}`)
    if (failedMessages.length > 0) toast.error(failedMessages.join('；'))
  } catch (e: any) {
    toast.error(`批量删除失败: ${e?.message ?? ''}`)
  } finally {
    busy.value = false
  }
}

async function emptyRecycle() {
  if (busy.value) return
  busy.value = true
  try {
    if (!(await confirmMsg('确定清空回收站？所有项目将被永久删除。'))) return
    const r: any = await recycleService.empty()
    if (!recycleWriteSucceeded(r)) {
      toast.error(r?.message || '操作未生效，请刷新后重试')
      return
    }
    await loadItems()
    selectedIds.value = []
  } catch (e: any) {
    toast.error(`清空失败: ${e?.message ?? ''}`)
  } finally {
    busy.value = false
  }
}

function formatDate(d?: string) {
  // 与全站列表一致：YYYY-MM-DD HH:mm（不再用 toLocaleString 的斜杠格式）；空值保留「-」。
  return d ? formatBusinessDateTime(d) : '-'
}
</script>

<style scoped>
.mod-view{display:flex;flex-direction:column;gap:var(--space-4);height:100%}
.view-header{background:var(--surface);border:1px solid var(--hairline)}
.o2-card{background:var(--surface);border-color:var(--hairline);box-shadow:var(--shadow-elev-2)}
.o2-brand{background:var(--brand);-webkit-background-clip:text;background-clip:text;color:transparent}
.btn-primary{background: var(--brand); transition: transform var(--duration-fast) var(--ease-out)}
.btn-danger{transition:transform var(--duration-fast) var(--ease-out)}
.btn-danger:hover{transform:translateY(-1px)}
.skel{background:linear-gradient(90deg,var(--surface-2) 25%,var(--surface) 50%,var(--surface-2) 75%);background-size:200% 100%;animation:ai-shimmer 1.6s var(--ease-out) infinite}
.view-header{padding:16px 24px}
.view-header h1{font-family: var(--font-family-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:20px;color:transparent;margin:0 0 4px;text-shadow:0 0 15px var(--brand-soft)}
.subtitle{font-size:12px;color:var(--ink-muted);margin:0;font-family:'JetBrains Mono',monospace}
.content-panel{flex:1;overflow-y:auto;padding:16px;display:flex;flex-direction:column;gap:16px}
.stats-row{display:grid;grid-template-columns:repeat(2,1fr);gap:12px}
.stat-card{padding:16px;text-align:center}
.stat-num{font-family: var(--font-family-sans, 'Inter', 'PingFang SC', 'Microsoft YaHei', sans-serif);font-size:28px;font-weight:700}
.stat-label{font-size:12px;color:var(--ink-muted);margin-top:4px}
.toolbar{display:flex;gap:8px;flex-wrap:wrap;align-items:center;margin-top:8px}
.filter-bar{display:flex;gap:8px;align-items:center;flex-wrap:wrap}
.search-input{flex:1;min-width:180px;padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--hairline);background:var(--surface-2);color:var(--ink);outline:none}
.filter-select{padding:8px 12px;border-radius:var(--radius-md);border:1px solid var(--hairline);background:var(--surface-2);color:var(--ink)}
.filter-count{font-size:12px;color:var(--ink-muted);white-space:nowrap}
.btn-primary{padding:8px 20px;background:var(--brand);color:#000;border:none;border-radius:var(--radius-md);font-size:13px;cursor:pointer;font-weight:600}
.btn-danger{padding:8px 20px;background:var(--color-error);color:#fff;border:none;border-radius:var(--radius-md);font-size:13px;cursor:pointer;font-weight:600}
.btn-danger:disabled{opacity:0.4;cursor:not-allowed}
.list-panel{flex:1}
.item-table{display:flex;flex-direction:column;gap:8px}
.table-header{display:grid;grid-template-columns:36px 2fr 1fr 160px 160px;padding:8px 12px;background:var(--surface-2);border-radius:var(--radius-sm);font-size:12px;color:var(--ink-muted);font-weight:600}
.table-row{display:grid;grid-template-columns:36px 2fr 1fr 160px 160px;padding:12px;align-items:center;transition:all var(--duration-fast);border:1px solid var(--border-subtle);border-radius:var(--radius-md);background:var(--surface-2)}
.table-row:hover{border-color:var(--brand)}
.col-check{display:flex;align-items:center}
.col-name{font-size:14px;font-weight:500;color:var(--ink)}
.col-id{font-size:11px;color:var(--ink-muted);font-family:'JetBrains Mono',monospace}
.col-date{font-size:12px;color:var(--ink-muted)}
.btn-del{padding:4px 10px;background:transparent;border:1px solid var(--color-error);color:var(--color-error);border-radius:var(--radius-sm);font-size:12px;cursor:pointer}
.btn-del:hover{background:var(--color-error);color:#fff}
.empty,.loading-row{display:flex;flex-direction:column;align-items:center;justify-content:center;padding:40px;color:var(--ink-muted);gap:12px;flex:1}
.ei{font-size:48px;opacity:0.4}
.empty-cta{margin-top:4px;padding:8px 16px;border:1px solid transparent;border-radius:var(--radius-md);background:var(--brand);color:#fff;font-size:13px;font-weight:600;cursor:pointer;transition:transform var(--duration-fast) var(--ease-out)}
.sk{height:40px;border-radius:var(--radius-md);background:var(--surface-2);animation:pulse 1.2s ease-in-out infinite}
@keyframes pulse{0%,100%{opacity:.4}50%{opacity:.8}}
.font-mono{font-family:'JetBrains Mono',monospace}
</style>
