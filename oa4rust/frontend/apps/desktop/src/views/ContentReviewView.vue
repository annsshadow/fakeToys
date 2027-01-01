<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, StatusTag, ConfirmDialog, DataTable } from '@oa4rust/ui'
import { Pagination } from '@oa4rust/ui'
import type { TableColumn } from '@oa4rust/ui'
import { requireSuccess, describeFailure } from './envelopeGuard'
import { formatBusinessDateTime } from '../utils/date'
import { unwrapPage } from '../utils/pageEnvelope'
import { clampPage } from '../utils/paging'
const keyword = ref(''); const appliedKeyword = ref(''); const selectedReviewId = ref(''); const selectedReviewTitle = ref('')
const reviewMessage = ref(''); const reviewError = ref(''); const reviewComment = ref(''); const confirmOpen = ref(false)
const drawerOpen = ref(false)
const pendingAction = ref<'approve' | 'reject' | null>(null)
const REVIEW_STATUSES = ['draft', 'pending', 'published', 'canceled'] as const
const selectedStatus = ref<string>('draft')
const page = ref(1)
const pageSize = ref(50)
function envelopeType(value: unknown): string { return value && typeof value === 'object' ? String((value as Record<string, unknown>).type ?? '') : '' }
function asRows(value: unknown): Record<string, unknown>[] {
  if (value && typeof value === 'object' && 'rows' in value) return unwrapPage(value).rows as Record<string, unknown>[]
  const v = value as any; const list = v?.data?.data ?? v?.data ?? v; return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}
const listQuery = useQuery({
  // issue-640：页码/页长/已提交关键词/状态全部以响应式 queryKey 订阅，交互后必须重新请求对应页。
  queryKey: computed(() => ['r15', 'content', 'review', page.value, pageSize.value, appliedKeyword.value, selectedStatus.value]),
  queryFn: async () => {
    const type = selectedStatus.value === 'all' ? undefined : selectedStatus.value === '' ? 'draft' : selectedStatus.value
    const response: any = await contentCenterService.listForReview({
      page: page.value,
      size: pageSize.value,
      keyword: appliedKeyword.value || undefined,
      type,
    })
    if (envelopeType(response) === 'error') throw new Error(describeFailure('待审列表加载失败', { message: response?.message ?? response?.prompt }))
    const pageData = unwrapPage(response)
    // 服务端按 status 精确过滤；信封未带 count 的旧 mock 场景，行级状态仍参与筛选，
    // 避免旧响应里 published 行混入草稿待审清单。
    const wanted = selectedStatus.value
    const rows = pageData.rows.filter((row: any) => {
      const status = String(row?.status ?? '').toLowerCase()
      return wanted === 'all' ? true : wanted === 'draft' || wanted === '' ? (status === 'draft' || status === '') : status === wanted
    })
    return { rows, total: pageData.total }
  },
})
const serverTotal = computed<number | null>(() => {
  const total = listQuery.data.value?.total ?? null
  if (total !== null) return total
  const kw = appliedKeyword.value.trim().toLowerCase()
  return kw ? null : (listQuery.data.value?.rows?.length ?? null)
})
const pendingReviews = computed(() => {
  const wanted = selectedStatus.value
  const kw = appliedKeyword.value.trim().toLowerCase()
  const rows = asRows(listQuery.data.value)
  return rows.filter((row) => {
    const matchKw = !kw || String(row.title ?? row.name ?? '').toLowerCase().includes(kw)
    const status = String(row.status ?? '').toLowerCase()
    const matchStatus = wanted === 'all' ? true : wanted === 'draft' || wanted === '' ? (status === 'draft' || status === '') : status === wanted
    return matchKw && matchStatus
  })
})
watch(serverTotal, (n) => {
  if (n === null) return
  const safe = clampPage(page.value, Math.max(1, Math.ceil(n / pageSize.value)))
  if (safe !== page.value) page.value = safe
})
const loadError = computed(() => { const e: any = listQuery.error.value; return e instanceof Error ? e.message : '' })
const columns: TableColumn[] = [
  { key: 'title', label: '标题' },
  { key: 'category', label: '栏目' },
  { key: 'creator', label: '提交人' },
  { key: 'time', label: '时间' },
  { key: 'status', label: '状态' },
  { key: 'view', label: '查看' },
]
function reviewRowKey(row: Record<string, unknown>): string { return String(row.id ?? '') }
function reviewRowAttrs(row: Record<string, unknown>): Record<string, string> {
  return { 'data-testid': 'content-review-row', tabindex: '0' }
}
function reload(): void { void listQuery.refetch() }
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
function clearKeyword(): void { keyword.value = ''; appliedKeyword.value = ''; page.value = 1 }
function onStatusChange(): void { page.value = 1 }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
function statusLabel(row: Record<string, unknown>): string {
  const s = String(row.status ?? '').toLowerCase(); if (!s) return '草稿'
  const labels: Record<string, string> = { draft: '草稿', pending: '审核中', published: '已发布', canceled: '已退回', rejected: '已退回' }
  return labels[s] ?? s
}
// issue-651：抽屉打开序号；关闭/重新选文档都会递增，令在途审核结果只归属发起它的上下文。
let drawerGeneration = 0
function selectReview(row: Record<string, unknown>): void {
  drawerGeneration += 1
  selectedReviewId.value = String(row.id ?? ''); selectedReviewTitle.value = String(row.title ?? row.name ?? '（未命名文档）')
  reviewMessage.value = ''; reviewError.value = ''; reviewComment.value = ''; drawerOpen.value = true
}
function closeDrawer(): void { drawerGeneration += 1; drawerOpen.value = false }

// t994：审核抽屉是手写 role=dialog，不在全局 modalFocus 管理范围内
// （它只接管 .modal-overlay 等类名）。这里补最小键盘语义：
// 打开时把焦点移入抽屉、Tab 在抽屉内循环、Escape 关闭、关闭后焦点回到触发行。
const actionsPanel = ref<HTMLElement | null>(null)
let drawerOpener: HTMLElement | null = null
const FOCUSABLE = 'a[href],button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])'
function focusablesIn(root: HTMLElement): HTMLElement[] {
  return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE))
}
function onDrawerKeydown(e: KeyboardEvent): void {
  if (!drawerOpen.value) return
  if (e.key === 'Escape') {
    e.preventDefault()
    e.stopPropagation()
    closeDrawer()
    return
  }
  if (e.key !== 'Tab') return
  const root = actionsPanel.value
  if (!root) return
  const list = focusablesIn(root)
  if (!list.length) {
    e.preventDefault()
    root.focus()
    return
  }
  const first = list.at(0) as HTMLElement
  const last = list.at(-1) as HTMLElement
  const active = document.activeElement
  if (e.shiftKey && (active === first || !root.contains(active))) {
    e.preventDefault()
    last.focus()
  } else if (!e.shiftKey && (active === last || !root.contains(active))) {
    e.preventDefault()
    first.focus()
  }
}
watch(drawerOpen, async (open) => {
  if (open) {
    drawerOpener = document.activeElement instanceof HTMLElement ? document.activeElement : null
    await nextTick()
    document.addEventListener('keydown', onDrawerKeydown, true)
    const root = actionsPanel.value
    ;(root ? (focusablesIn(root).at(0) ?? root) : null)?.focus()
  } else {
    document.removeEventListener('keydown', onDrawerKeydown, true)
    if (drawerOpener?.isConnected) drawerOpener.focus()
    drawerOpener = null
  }
})
onBeforeUnmount(() => document.removeEventListener('keydown', onDrawerKeydown, true))
// 防重（t486）：确认框关闭后请求仍在飞，连点确认会重复提交；busy 旗标挡住重入。
const reviewBusy = ref(false)
async function review(id: string, action: 'approve' | 'reject'): Promise<void> {
  if (reviewBusy.value) return
  reviewMessage.value = ''; reviewError.value = ''
  // t105 M4：先校验再置 busy；旧顺序在早退时把 busy 永久卡在 true。
  if (!id) { reviewError.value = '请先点选一条待审内容（需要 document id）'; return }
  const comment = reviewComment.value.trim()
  if (!comment) { reviewError.value = '请填写审核意见后再提交（审核意见必填）'; return }
  const generation = drawerGeneration
  const docTitle = selectedReviewTitle.value || id
  reviewBusy.value = true
  try {
    // 审核意见随操作一次提交，由门面路由到既有 /review 端点写审计表；失败时停留本页。
    const response: any = requireSuccess(await contentCenterService.review(id, action, comment))
    // 切换文档后旧请求的成功/失败反馈不得改写新文档的草稿、选中 ID 或提示。
    const stillCurrent = generation === drawerGeneration && drawerOpen.value && selectedReviewId.value === id
    const failure = envelopeType(response) === 'error' ? String(response?.message ?? response?.prompt ?? '') : ''
    if (failure && /not found|error|fail/i.test(failure)) {
      if (stillCurrent) reviewError.value = describeFailure('审核失败', { message: failure })
      return
    }
    // 列表可独立刷新；成功提示明确指向实际处理的文档。
    await listQuery.refetch()
    if (!stillCurrent) return
    reviewMessage.value = (action === 'approve' ? '已发布该文档' : '已退回该文档（撤销发布并恢复草稿）') + '「' + docTitle + '」'
    reviewMessage.value += '；审核意见：' + comment + '（已提交）'
    reviewComment.value = ''
  } catch (error) {
    if (generation === drawerGeneration && drawerOpen.value && selectedReviewId.value === id) {
      reviewError.value = describeFailure('审核失败', error)
    }
  } finally { reviewBusy.value = false }
}
function doReview(action: 'approve' | 'reject'): void {
  if (!selectedReviewId.value) { reviewError.value = '请先点选一条待审内容（需要 document id）'; return }
  const comment = reviewComment.value.trim()
  if (!comment) { reviewError.value = '请填写审核意见后再提交（审核意见必填）'; return }
  pendingAction.value = action; confirmOpen.value = true
}
function confirmReview(): void { const action = pendingAction.value; confirmOpen.value = false; pendingAction.value = null; if (action) void review(selectedReviewId.value, action) }
function cancelReview(): void { confirmOpen.value = false; pendingAction.value = null }
function confirmText(): string {
  const a = pendingAction.value === 'approve' ? '通过（发布）' : '退回（撤销发布）'
  return '确认' + a + '文档「' + (selectedReviewTitle.value || selectedReviewId.value) + '」？' + '\n审核意见：' + reviewComment.value.trim() + '\n此操作将变更文档发布状态且不可在本页撤销。'
}
const reviewLabelMap: Record<string, string> = { draft: '草稿', pending: '审核中', published: '已发布', canceled: '已退回', rejected: '已退回' }
</script>
<template>
  <div class="page-shell content-review" data-testid="content-review-view">
    <PageHeader title="内容中心 · 内容审核" subtitle="集中审核待发布内容：通过 / 退回在列表上下文内闭环" />
    <NoticeBar tone="info" text="待审清单来自内容审核列表，点选一行即可发布或撤销发布；失败时如实显示系统给出的原因。" />
    <NoticeBar tone="warn" text="审核意见会随本次操作一起提交；若提交未成功，会显示真实失败原因。" />
    <AsyncState :loading="listQuery.isLoading.value" :error="loadError" @retry="reload">
      <section class="o2-card list-panel" data-testid="content-review-list">
        <div class="o2-panel-head">
          <h2>待审列表</h2>
          <span class="o2-panel-head__meta">共 {{ serverTotal ?? pendingReviews.length }} 条</span>
        </div>
        <form class="o2-searchbar" @submit.prevent="onSearch">
          <span class="o2-searchbar__field">
            <label class="o2-searchbar__label" for="review-q">搜索标题</label>
            <input id="review-q" v-model="keyword" aria-label="搜索待审标题" placeholder="搜索标题" />
          </span>
          <span class="o2-searchbar__field o2-searchbar__field--compact">
            <label class="o2-searchbar__label" for="review-status">状态筛选</label>
            <select id="review-status" v-model="selectedStatus" aria-label="按状态筛选" @change="onStatusChange"><option v-for="s in REVIEW_STATUSES" :key="s" :value="s">{{ statusLabel({ status: s }) }}</option><option value="all">全部状态</option></select>
          </span>
          <span class="o2-searchbar__actions">
            <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
            <button v-if="appliedKeyword" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearKeyword">清除筛选</button>
          </span>
        </form>
        <EmptyState v-if="pendingReviews.length === 0" title="暂无待审内容" description="调整检索条件或稍后重试" />
        <DataTable
          v-else
          :columns="columns"
          :rows="pendingReviews"
          :row-key="reviewRowKey"
          :selected-key="selectedReviewId"
          :row-attrs="reviewRowAttrs"
          @row-click="selectReview"
        >
          <template #cell-title="{ row }"><span class="o2-cell-strong">{{ String(row.title ?? row.name ?? '').trim() ? String(row.title ?? row.name ?? '') : '未命名文档' }}</span></template>
          <template #cell-category="{ row }">{{ String(row.category_name ?? row.categoryName ?? row.category_title ?? row.category_id ?? '—').trim() || '—' }}</template>
          <template #cell-creator="{ row }">{{ String(row.creatorName ?? row.submitter ?? row.creator ?? '—') }}</template>
          <template #cell-time="{ row }">{{ row.create_time ? formatBusinessDateTime(row.create_time) : '—' }}</template>
          <template #cell-status="{ row }"><StatusTag :status="String(row.status ?? '')" :labelMap="reviewLabelMap" /></template>
          <template #cell-view="{ row }"><router-link class="detail-link o2-cta-link" :to="'/content/detail/' + String(row.id ?? '') + '?source=document'" @click.stop>查看内容（文档） <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link></template>
        </DataTable>
        <Pagination v-if="pendingReviews.length" :page="page" :page-size="pageSize" :total="serverTotal" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </section>
      <div v-if="drawerOpen" class="o2-drawer-backdrop" @click="closeDrawer"></div>
      <section v-if="drawerOpen" ref="actionsPanel" tabindex="-1" class="o2-card actions-panel" data-testid="content-review-actions" role="dialog" aria-label="审核动作">
        <button type="button" class="o2-drawer-close" aria-label="关闭审核抽屉" @click="closeDrawer">×</button>
        <div class="o2-panel-head">
          <h2>审核动作</h2>
          <span class="o2-panel-head__meta">逐条办理</span>
        </div>
        <EmptyState v-if="!selectedReviewId" title="请先点选一条待审内容" />
        <div v-else class="actions-body">
          <p>当前选中：{{ selectedReviewTitle || selectedReviewId }}（文档 ID：{{ selectedReviewId }}）</p>
          <label class="comment-label" for="review-comment">审核意见（必填，将随本次操作提交）</label>
          <textarea id="review-comment" class="comment-input" v-model="reviewComment" rows="3" aria-label="审核意见" placeholder="请填写审核意见，例如通过理由或退回原因"></textarea>
          <div class="action-buttons">
            <button type="button" class="o2-btn o2-btn--primary o2-btn--sm" @click="doReview('approve')">通过</button>
            <button type="button" class="o2-btn o2-btn--danger o2-btn--sm" @click="doReview('reject')">退回</button>
          </div>
        </div>
        <p v-if="reviewMessage" class="state success-state" role="status">{{ reviewMessage }}</p>
        <p v-if="reviewError" class="state error-state" role="alert">{{ reviewError }}</p>
      </section>
    </AsyncState>
    <ConfirmDialog :open="confirmOpen" title="确认审核操作" :message="confirmText()" confirm-text="确认执行" tone="warning" :busy="reviewBusy" @confirm="confirmReview" @cancel="cancelReview" />
  </div>
</template>
<style scoped>
/* 布局胶水；检索条 / 表格 / 抽屉容器一律消费 o2-design.css 共享原语。 */
.list-panel { margin-bottom: var(--space-3); }
.o2-searchbar__field--compact { flex: 0 0 180px; }
:deep(.o2-table tbody tr) { cursor: pointer; }
:deep(.o2-table tbody tr.is-selected) { box-shadow: inset 3px 0 0 var(--brand); }
.actions-panel { position: fixed; right: 0; top: 0; bottom: 0; width: min(440px, 100vw); z-index: 21; overflow-y: auto; padding: var(--space-5); box-sizing: border-box; margin: 0; border-left: 1px solid var(--hairline); border-radius: 0; box-shadow: var(--shadow-elev-3); }
.actions-body { display: flex; flex-direction: column; gap: var(--space-2); }
.actions-body p { margin: 0; color: var(--ink-secondary); font-size: var(--font-size-sm); }
.action-buttons { display: flex; gap: var(--space-2); margin-top: var(--space-2); }
.comment-label { display: block; margin-top: var(--space-2); color: var(--ink-muted); font-size: var(--font-size-xs); }
.comment-input { box-sizing: border-box; width: 100%; margin-top: 4px; padding: var(--space-2) var(--space-3); border: 1px solid var(--hairline); border-radius: var(--radius-sm); background: var(--surface); color: var(--ink); font: inherit; font-size: var(--font-size-sm); resize: vertical; }
.comment-input:focus-visible { border-color: var(--brand); outline: 2px solid var(--brand-soft); outline-offset: 1px; }
.success-state { color: var(--success); }
.error-state { color: var(--color-error); }
.detail-link { display: inline-block; }
</style>
