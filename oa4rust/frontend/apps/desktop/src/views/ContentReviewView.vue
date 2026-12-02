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
const reviewMessage = ref('')
const reviewError = ref('')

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
    const status = String(row.reviewStatus ?? row.status ?? '')
    const matchPending = !status || /待审|pending|review/i.test(status)
    return matchKw && matchPending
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

function selectReview(row: Record<string, unknown>): void {
  selectedReviewId.value = String(row.id ?? '')
  reviewMessage.value = ''
  reviewError.value = ''
}

async function review(id: string, action: 'approve' | 'reject'): Promise<void> {
  reviewMessage.value = ''
  reviewError.value = ''
  if (!id) {
    reviewError.value = '请先点选一条待审内容（需要 document id）'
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
          <button type="submit" class="btn-sm">搜索</button>
        </form>
        <p v-if="listQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="pendingReviews.length === 0" class="state" role="alert">暂无待审内容</p>
        <table v-else class="review-table">
          <thead>
            <tr><th>标题</th><th>栏目</th><th>提交人</th><th>时间</th><th>查看</th></tr>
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
              <td>{{ String(row.category ?? row.column ?? '—') }}</td>
              <td>{{ String(row.submitter ?? row.editor ?? '—') }}</td>
              <td>{{ String(row.submitTime ?? row.updateTime ?? '—') }}</td>
              <td>
                <router-link :to="'/app/content/detail/' + String(row.id ?? '')">查看内容</router-link>
              </td>
            </tr>
          </tbody>
        </table>
      </section>

      <section class="glass-card actions-panel" data-testid="content-review-actions">
        <h2>审核动作</h2>
        <p v-if="!selectedReviewId" class="state" role="alert">请先在左侧点选一条待审内容</p>
        <template v-else>
          <p>当前选中：{{ selectedReviewId }}</p>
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
.review-table th, .review-table td { text-align: left; padding: 6px 8px; border-bottom: 1px solid var(--line, #ddd); }
.review-table tbody tr { cursor: pointer; }
.review-table tbody tr.selected { outline: 2px solid var(--accent, #4c8bf5); }
.action-buttons { display: flex; gap: 8px; margin-top: 8px; }
.semantic-note { font-size: 12px; color: var(--muted, #666); }
</style>
