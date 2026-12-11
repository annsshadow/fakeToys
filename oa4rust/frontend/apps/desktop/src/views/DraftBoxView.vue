<script setup lang="ts">
import { draftService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import { AsyncState, ConfirmDialog, DataTable, EmptyState, NoticeBar, PageHeader, Pagination, StatusTag } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { describeFailure, requireSuccess } from './envelopeGuard'
import { formatBusinessDateTime } from '../utils/date'

/**
 * 审批与任务 · 草稿箱：列表 / 继续编辑 / 删除全部走 /processplatform/assemble/surface/draft 真端点。
 * listMine 返回 legacy_success 信封（data 行 + count 总数），分页总数取信封 count，不取页长。
 * 行字段由后端决定：标题/流程名/状态缺失时显示占位，不臆造数据。
 */
const router = useRouter()
const qc = useQueryClient()

const page = ref(1)
const pageSize = ref(20)

interface DraftListPage { rows: Record<string, unknown>[]; total: number }

const listQuery = useQuery({
  queryKey: computed(() => ['r516', 'draft', 'list', page.value, pageSize.value]),
  queryFn: async (): Promise<DraftListPage> => {
    const response = requireSuccess(await draftService.listMine(page.value, pageSize.value)) as { data?: unknown; count?: unknown }
    const payload = response?.data ?? response
    const list = Array.isArray(payload) ? (payload as Record<string, unknown>[]) : []
    const count = Number((response as { count?: unknown })?.count)
    return { rows: list, total: Number.isFinite(count) ? count : list.length }
  },
})
const rows = computed<Record<string, unknown>[]>(() => listQuery.data.value?.rows ?? [])
const total = computed(() => listQuery.data.value?.total ?? 0)
const loadError = computed(() => {
  const e: unknown = listQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reload(): void { void listQuery.refetch() }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }

const columns: TableColumn[] = [
  { key: 'title', label: '标题' },
  { key: 'processName', label: '流程名', width: '180px' },
  { key: 'createTime', label: '创建时间', width: '180px' },
  { key: 'status', label: '状态', width: '96px' },
]

function draftTitle(row: Record<string, unknown>): string {
  const raw = String(row.title ?? row.xtitle ?? '').trim()
  return raw || '未命名草稿'
}
function draftProcessName(row: Record<string, unknown>): string {
  const raw = String(row.processName ?? row.xprocessName ?? '').trim()
  return raw || '—'
}
const DRAFT_PROCESS_NAME_LABELS: Record<string, string> = { 'seed-approval-flow': '审批流程' }
/** 流程名展示：机器键映射中文，空串/缺失回落破折号，未知非空与中文原值原样（语义与 t234/t236/t239 一致）。 */
function displayDraftProcessName(raw?: string | null): string {
  const value = String(raw ?? '')
  const key = value.trim().toLowerCase()
  if (!key) return '—'
  return DRAFT_PROCESS_NAME_LABELS[key] ?? value
}
function draftTime(row: Record<string, unknown>): string {
  // 后端时间戳带微秒与时区后缀：统一到分钟（YYYY-MM-DD HH:mm），空值保留「—」。
  const raw = String(row.createTime ?? row.xcreateTime ?? '').trim()
  return raw ? formatBusinessDateTime(raw) : '—'
}
const DRAFT_STATUS_LABELS: Record<string, string> = { draft: '草稿', started: '已发起' }
function draftStatus(row: Record<string, unknown>): string {
  const raw = String(row.status ?? row.xstatus ?? '').trim()
  return raw || '草稿'
}

// ── 继续编辑：带草稿 id 回发起页，由发起页 draftService.get(id) 回填 ──────
function continueEdit(row: Record<string, unknown>): void {
  const id = String(row.id ?? '')
  if (!id) return
  void router.push({ path: '/approval/start', query: { draft: id } })
}

// ── 删除：二次确认，文案如实说明不可恢复 ──────────────────────────────
const confirmOpen = ref(false)
const pendingDelete = ref<Record<string, unknown> | null>(null)
const busy = ref(false)
const writeError = ref('')
const writeNotice = ref('')
const deleteMessage = computed(() => {
  const row = pendingDelete.value
  if (!row) return ''
  const title = draftTitle(row)
  return '确认删除草稿「' + title + '」？删除后不可恢复，已填写的表单内容会一并丢失。'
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
    requireSuccess(await draftService.remove(String(row.id ?? '')))
    writeNotice.value = '草稿已删除'
    // 删掉的是本页最后一条时回退一页，避免停在空页。
    if (page.value > 1 && rows.value.length - 1 <= (page.value - 1) * pageSize.value) page.value -= 1
    await qc.invalidateQueries({ queryKey: ['r516', 'draft', 'list'] })
  } catch (error) {
    writeError.value = describeFailure('删除草稿失败', error)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="page-shell draft-box-view" data-testid="draft-box-view">
    <PageHeader title="草稿箱" subtitle="保存的流程草稿集中在这里：可继续编辑或删除" />
    <NoticeBar tone="info" text="草稿只保存表单内容；继续编辑会回到发起流程页，请重新核对后再发起。" />

    <p v-if="writeError" class="state error-state" role="alert" data-testid="draft-write-error">{{ writeError }}</p>
    <p v-if="writeNotice" class="state" role="status" data-testid="draft-write-notice">{{ writeNotice }}</p>

    <AsyncState :loading="listQuery.isLoading.value" :error="loadError" @retry="reload">
      <section class="o2-card draft-panel">
        <div class="o2-panel-head">
          <h2>我的草稿</h2>
          <span class="o2-panel-head__meta">共 {{ total }} 条</span>
        </div>
        <EmptyState v-if="rows.length === 0" title="暂无保存的草稿" description="在发起流程页填写后点「保存草稿」就会出现在这里" />
        <template v-else>
          <DataTable :columns="columns" :rows="rows" :row-key="(row) => String(row.id ?? '')">
            <template #cell-title="{ row }">
              <span class="draft-title">{{ draftTitle(row) }}</span>
            </template>
            <template #cell-processName="{ row }">{{ displayDraftProcessName(draftProcessName(row)) }}</template>
            <template #cell-createTime="{ row }">{{ draftTime(row) }}</template>
            <template #cell-status="{ row }">
              <StatusTag :status="draftStatus(row)" :label-map="DRAFT_STATUS_LABELS" />
            </template>
            <template #actions="{ row }">
              <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="busy" @click.stop="continueEdit(row)">继续编辑</button>
              <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" :disabled="busy" @click.stop="requestDelete(row)">删除</button>
            </template>
          </DataTable>
          <Pagination :page="page" :page-size="pageSize" :total="total" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
        </template>
      </section>
    </AsyncState>

    <ConfirmDialog
      :open="confirmOpen"
      title="删除草稿"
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
.draft-panel { display: flex; flex-direction: column; gap: var(--space-3); }
.draft-title { font-weight: var(--font-weight-semibold); color: var(--ink); }
/* 窄屏下让表格在 o2-table-wrap 内横向滚动，而不是把列压成一字一行 */
.draft-panel :deep(.o2-table) { min-width: 640px; }
</style>
