<script setup lang="ts">
import { collectService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination, ConfirmDialog, DataTable } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { collectMutationErrorMessage } from './collectError'
import { requireSuccess } from './envelopeGuard'
import { formatBusinessDateTime } from '../utils/date'

/**
 * 内容中心 · 我的收藏：列表 / 新增 / 删除全部走 /program/collect 真端点。
 * list 无服务端分页，按 ContentFilesView / MyTeamView 同口径做本地分页
 * （rows.length 当 total）；错误文案统一复用 collectError.ts，不复制第二份。
 */
const qc = useQueryClient()

const listQuery = useQuery({
  queryKey: ['collect', 'list'],
  queryFn: async () => requireSuccess(await collectService.list()),
})

function asRows(value: unknown): Record<string, unknown>[] {
  const payload = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(payload) ? (payload as Record<string, unknown>[]) : []
}
const rows = computed(() => asRows(listQuery.data.value))
const loadError = computed(() => {
  const e: any = listQuery.error.value
  return e instanceof Error ? e.message : ''
})

// 本地分页：后端一次返回全部收藏，total 即当前行数。
const page = ref(1)
const pageSize = ref(20)
const total = computed(() => rows.value.length)
const pagedRows = computed(() =>
  rows.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value),
)
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
function reload(): void { void qc.invalidateQueries({ queryKey: ['collect', 'list'] }) }

const columns: TableColumn[] = [
  { key: 'title', label: '标题', width: '180px' },
  { key: 'url', label: '链接' },
  { key: 'createTime', label: '创建时间', width: '180px' },
]

const busy = ref(false)
const writeError = ref('')
const writeNotice = ref('')

// ── 新增：页内可展开表单，标题与链接必填 ─────────────────────────────
const formOpen = ref(false)
const formTitle = ref('')
const formUrl = ref('')
const formError = ref('')
function toggleForm(): void {
  formOpen.value = !formOpen.value
  formError.value = ''
}
async function submitCreate(): Promise<void> {
  if (busy.value) return
  formError.value = ''
  writeError.value = ''
  writeNotice.value = ''
  const title = formTitle.value.trim()
  const url = formUrl.value.trim()
  if (!title) { formError.value = '标题必填'; return }
  if (!url) { formError.value = '链接必填'; return }
  busy.value = true
  try {
    const response: any = requireSuccess(await collectService.create({ title, url }))
    const payload = response?.data ?? response
    // created:false 表示同一 person+url 已存在（后端幂等去重），不算失败。
    writeNotice.value = payload?.created === false ? '该链接已在收藏里' : '已加入收藏'
    formTitle.value = ''
    formUrl.value = ''
    formOpen.value = false
    page.value = 1
    await qc.invalidateQueries({ queryKey: ['collect', 'list'] })
  } catch (error) {
    writeError.value = collectMutationErrorMessage(error)
  } finally {
    busy.value = false
  }
}

// ── 删除：二次确认，文案如实说明只从列表移除 ─────────────────────────
const confirmOpen = ref(false)
const pendingDelete = ref<Record<string, unknown> | null>(null)
const deleteMessage = computed(() => {
  const row = pendingDelete.value
  if (!row) return ''
  const title = String(row.title ?? '')
  return `确认删除${title ? '「' + title + '」' : '这条收藏'}？删除后不可恢复：链接仍可访问，但不会再出现在这个列表里。`
})
function requestDelete(row: Record<string, unknown>): void {
  pendingDelete.value = row
  writeError.value = ''
  writeNotice.value = ''
  confirmOpen.value = true
}
function cancelDelete(): void {
  confirmOpen.value = false
  pendingDelete.value = null
}
async function confirmDelete(): Promise<void> {
  const row = pendingDelete.value
  confirmOpen.value = false
  pendingDelete.value = null
  if (!row || busy.value) return
  busy.value = true
  writeError.value = ''
  writeNotice.value = ''
  try {
    requireSuccess(await collectService.remove(String(row.id ?? '')))
    writeNotice.value = '收藏已删除'
    // 删掉的是本页最后一条时回退一页，避免停在空页。
    if (page.value > 1 && rows.value.length - 1 <= (page.value - 1) * pageSize.value) page.value -= 1
    await qc.invalidateQueries({ queryKey: ['collect', 'list'] })
  } catch (error) {
    writeError.value = collectMutationErrorMessage(error)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="page-shell collect-view" data-testid="collect-view">
    <PageHeader title="内容中心 · 我的收藏" subtitle="收藏的链接集中在这里：可新增、打开与删除">
      <template #actions>
        <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="busy" @click="toggleForm">
          {{ formOpen ? '收起新增表单' : '新增收藏' }}
        </button>
      </template>
    </PageHeader>
    <NoticeBar tone="info" text="列表由后端按当前登录人过滤；链接为空时显示「—」。" />

    <form v-if="formOpen" class="o2-card collect-form" @submit.prevent="submitCreate">
      <div class="o2-panel-head">
        <h2>新增收藏</h2>
        <span class="o2-panel-head__meta">标题与链接都必填</span>
      </div>
      <label class="collect-field" for="collect-title">
        <span>标题</span>
        <input id="collect-title" v-model="formTitle" class="o2-input" placeholder="例如：季度报销制度" :disabled="busy" />
      </label>
      <label class="collect-field" for="collect-url">
        <span>链接</span>
        <input id="collect-url" v-model="formUrl" class="o2-input" placeholder="https://…" :disabled="busy" />
      </label>
      <p v-if="formError" class="state error-state" role="alert">{{ formError }}</p>
      <div class="collect-form-actions">
        <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm" :disabled="busy">{{ busy ? '提交中…' : '保存收藏' }}</button>
        <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy" @click="toggleForm">取消</button>
      </div>
    </form>

    <p v-if="writeError" class="state error-state" role="alert" data-testid="collect-write-error">{{ writeError }}</p>
    <p v-if="writeNotice" class="state success-state" role="status" data-testid="collect-write-notice">{{ writeNotice }}</p>

    <AsyncState :loading="listQuery.isLoading.value" :error="loadError" @retry="reload">
      <section class="o2-card collect-panel">
        <div class="o2-panel-head">
          <h2>收藏列表</h2>
          <span class="o2-panel-head__meta">共 {{ total }} 条</span>
        </div>
        <EmptyState v-if="rows.length === 0" title="还没有收藏任何内容" description="在浏览页或内容详情点收藏后会出现在这里" />
        <template v-else>
          <DataTable :columns="columns" :rows="pagedRows" :row-key="(row) => String(row.id ?? '')">
            <template #cell-title="{ row }">
              <span class="collect-title">{{ String(row.title ?? '') || '未命名收藏' }}</span>
            </template>
            <template #cell-url="{ row }">
              <a v-if="String(row.url ?? '')" :href="String(row.url)" target="_blank" rel="noopener noreferrer" class="collect-link" :title="String(row.url)">{{ String(row.url) }}</a>
              <span v-else>—</span>
            </template>
            <template #cell-createTime="{ row }">{{ formatBusinessDateTime(row.createTime ?? row.create_time ?? '') || '—' }}</template>
            <template #actions="{ row }">
              <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :disabled="busy" @click.stop="requestDelete(row)">删除</button>
            </template>
          </DataTable>
          <Pagination :page="page" :page-size="pageSize" :total="total" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
        </template>
      </section>
    </AsyncState>

    <ConfirmDialog
      :open="confirmOpen"
      title="删除收藏"
      :message="deleteMessage"
      confirm-text="确认删除"
      tone="danger"
      :busy="busy"
      @confirm="confirmDelete"
      @cancel="cancelDelete"
    />
  </div>
</template>

<style scoped>
.collect-panel { display: flex; flex-direction: column; gap: var(--space-3); }
.collect-form { display: flex; flex-direction: column; gap: var(--space-2); margin-bottom: var(--space-4); }
.collect-field { display: flex; flex-direction: column; gap: var(--space-1); color: var(--ink-secondary); font-size: var(--font-size-sm); }
.collect-form-actions { display: flex; gap: var(--space-2); }
.collect-title { display: inline-block; min-width: 140px; white-space: nowrap; font-weight: var(--font-weight-semibold); color: var(--ink); }
.collect-link { display: inline-block; max-width: 320px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; vertical-align: bottom; color: var(--brand); }
/* 窄屏下让表格在 o2-table-wrap 内横向滚动，而不是把标题列压成一字一行 */
.collect-panel :deep(.o2-table) { min-width: 560px; }
</style>
