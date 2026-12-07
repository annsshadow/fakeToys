<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

/**
 * P4-03 内容审核：主管/运营集中审核待发布内容，列表上下文内闭环。
 * R15b 修复 R15-F1：待审清单走 document 维度 POST /api/document/list/document，
 * 通过/退回走 PUT /api/document/publish/{id} 与 /{id}/cancel，直接改同一 document 状态。
 * 列表行 id 即审核入参，id 域闭环；响应信封 error/not found 显式提示，不冒充成功。
 */
const keyword = ref('')
const appliedKeyword = ref('')
const selectedReviewId = ref('')
const selectedReviewTitle = ref('')
const reviewMessage = ref('')
const reviewError = ref('')
const reviewComment = ref('')
// R1-C：状态筛选枚举，默认 draft 保持待审语义；all 表示不过滤
const REVIEW_STATUSES = ['draft', 'pending', 'published', 'canceled'] as const
const selectedStatus = ref<string>('draft')

function asRows(value: unknown): Record<string, unknown>[] {
  const v = value as any
  const list = v?.data?.data ?? v?.data ?? v
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}

function envelopeType(value: unknown): string {
  const v = value as any
  return String(v?.type ?? v?.data?.type ?? '').toLowerCase()
}

function envelopeMessage(value: unknown): string {
  const v = value as any
  return String(v?.message ?? v?.data?.message ?? '')
}

const listQuery = useQuery({
  queryKey: ['r15', 'content', 'review'],
  queryFn: async () => {
    const response: any = await contentCenterService.listForReview()
    return asRows(response)
  },
})

const pendingReviews = computed(() => {
  const kw = appliedKeyword.value.trim().toLowerCase()
  return (listQuery.data.value ?? []).filter((row) => {
    const matchKw = !kw || String(row.title ?? row.name ?? '').toLowerCase().includes(kw)
    const status = String(row.status ?? '').toLowerCase()
    const wanted = selectedStatus.value
    // 默认 draft 分支保留空状态兜底；其余枚举按名精确匹配；all 不过滤
    const matchStatus = wanted === 'all'
      ? true
      : wanted === 'draft'
        ? (status === 'draft' || status === '')
        : status === wanted
    return matchKw && matchStatus
  })
})

const loadError = computed(() => {
  const e = listQuery.error.value
  return e instanceof Error ? e.message : ''
})

function reload(): void { void listQuery.refetch() }

function onSearch(): void {
  appliedKeyword.value = keyword.value.trim()
}

function statusLabel(row: Record<string, unknown>): string {
  const s = String(row.status ?? '').toLowerCase()
  if (!s) return '草稿'
  const labels: Record<string, string> = { draft: '草稿', pending: '审核中', published: '已发布', canceled: '已退回', rejected: '已退回' }
  return labels[s] ?? s
}

function selectReview(row: Record<string, unknown>): void {
  selectedReviewId.value = String(row.id ?? '')
  selectedReviewTitle.value = String(row.title ?? row.name ?? '（未命名文档）')
  reviewMessage.value = ''
  reviewError.value = ''
  reviewComment.value = ''
}

async function review(id: string, action: 'approve' | 'reject'): Promise<void> {
  reviewMessage.value = ''
  reviewError.value = ''
  if (!id) {
    reviewError.value = '请先点选一条待审内容（需要 document id）'
    return
  }
  const comment = reviewComment.value.trim()
  // R1-C：审核意见必填，杜绝无痕审核
  if (!comment) {
    reviewError.value = '请填写审核意见后再提交（审核意见必填）'
    return
  }
  // R1-C：二次确认，误操作可在此终止；门面 review 只接收 (id, action)，意见本地留痕
  const actionLabel = action === 'approve' ? '通过（发布）' : '退回（撤销发布）'
  if (!window.confirm(`确认${actionLabel}文档「${selectedReviewTitle.value || id}」？\n审核意见：${comment}\n此操作将变更文档发布状态且不可在本页撤销。`)) {
    reviewError.value = ''
    return
  }
  try {
    const response: any = await contentCenterService.review(id, action)
    const type = envelopeType(response)
    const msg = envelopeMessage(response)
    if (type === 'error' || (msg && /not found|error|fail/i.test(msg))) {
      reviewError.value = msg || '审核失败：后端未确认该文档'
      return
    }
    reviewMessage.value = action === 'approve' ? '已发布该文档' : '已撤销发布该文档'
    reviewMessage.value += `；审核意见：${comment}（本地留痕，门面 review 不承载意见字段）`
    await listQuery.refetch()
  } catch (error) {
    reviewError.value = error instanceof Error ? error.message : '审核请求失败'
  }
}

function doReview(action: 'approve' | 'reject'): void {
  void review(selectedReviewId.value, action)
}
</script>

<template>
  <div class="content-review ai-page" data-testid="content-review-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>内容中心 · 内容审核</h1>
        <p>集中审核待发布内容：通过 / 退回在列表上下文内闭环</p>
        <p class="semantic-note" role="note">
          待审清单来自 document 维度，点选行 id 即发布 / 撤销发布入参，同一文档闭环；
          后端 error / not found 时界面如实提示，不冒充审核成功。
        </p>
      </div>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>

    <div v-else class="content-review-layout">
      <section class="glass-card list-panel" data-testid="content-review-list">
        <h2>待审列表</h2>
        <form class="search-form" @submit.prevent="onSearch">
          <label class="sr-only" for="review-q">搜索标题</label>
          <input id="review-q" v-model="keyword" aria-label="搜索待审标题" placeholder="搜索标题" />
          <label class="sr-only" for="review-status">状态筛选</label>
          <select id="review-status" v-model="selectedStatus" aria-label="按状态筛选">
            <option v-for="s in REVIEW_STATUSES" :key="s" :value="s">{{ statusLabel({ status: s }) }}</option>
            <option value="all">全部状态</option>
          </select>
          <button type="submit" class="btn-sm">搜索</button>
        </form>
        <p v-if="listQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="pendingReviews.length === 0" class="state" role="alert">暂无待审内容</p>
        <table v-else class="review-table">
          <thead>
            <tr><th>标题</th><th>栏目</th><th>提交人</th><th>时间</th><th>状态</th><th>查看</th></tr>
          </thead>
          <tbody>
            <tr
              v-for="row in pendingReviews"
              :key="String(row.id ?? '')"
              data-testid="content-review-row"
              :class="{ selected: selectedReviewId === String(row.id ?? '') }"
              @click="selectReview(row)"
            >
              <td>{{ String(row.title ?? row.name ?? '—') }}</td>
              <td>{{ String(row.categoryName ?? row.category_title ?? row.category_id ?? '—') }}</td>
              <td>{{ String(row.creatorName ?? row.submitter ?? row.creator ?? '—') }}</td>
              <td>{{ String(row.create_time ?? '—') }}</td>
              <td>{{ statusLabel(row) }}</td>
              <td>
                <router-link :to="'/app/content/detail/' + String(row.id ?? '') + '?source=document'">查看内容（文档）</router-link>
              </td>
            </tr>
          </tbody>
        </table>
      </section>

      <section class="glass-card actions-panel" data-testid="content-review-actions">
        <h2>审核动作</h2>
        <p v-if="!selectedReviewId" class="state" role="alert">请先在左侧点选一条待审内容</p>
        <template v-else>
          <p>当前选中：{{ selectedReviewTitle || selectedReviewId }}（文档 ID：{{ selectedReviewId }}）</p>
          <label class="comment-label" for="review-comment">审核意见（必填，将随本次操作留痕）</label>
          <textarea id="review-comment" class="comment-input" v-model="reviewComment" rows="3" aria-label="审核意见" placeholder="请填写审核意见，例如通过理由或退回原因"></textarea>
          <div class="action-buttons">
            <button type="button" class="btn-sm approve" @click="doReview('approve')">通过</button>
            <button type="button" class="btn-sm reject" @click="doReview('reject')">退回</button>
          </div>
        </template>
        <p v-if="reviewMessage" class="state success-state" role="status">{{ reviewMessage }}</p>
        <p v-if="reviewError" class="state error-state" role="alert">{{ reviewError }}</p>
      </section>
    </div>
  </div>
</template>

<style scoped>
.content-review-layout { display: grid; grid-template-columns: minmax(320px, 2fr) minmax(240px, 1fr); gap: 12px; align-items: start; }
.search-form { display: flex; gap: 8px; margin: 8px 0; }
.review-table { width: 100%; border-collapse: collapse; }
.review-table th, .review-table td { text-align: left; padding: 6px 8px; border-bottom: 1px solid var(--border-subtle); }
.review-table tbody tr { cursor: pointer; }
.review-table tbody tr.selected { outline: 2px solid var(--border-active); }
.action-buttons { display: flex; gap: 8px; margin-top: 8px; }
.comment-label { display: block; margin-top: 8px; font-size: 12px; color: var(--text-muted); }
.comment-input { width: 100%; box-sizing: border-box; margin-top: 4px; border: 1px solid var(--border-subtle); border-radius: 6px; padding: 6px 8px; font: inherit; resize: vertical; }
.semantic-note { font-size: 12px; color: var(--text-muted); }
</style>
