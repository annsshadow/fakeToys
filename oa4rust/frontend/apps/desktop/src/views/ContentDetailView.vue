<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { StatusTag } from '@oa4rust/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed } from 'vue'
import { useRoute } from 'vue-router'

/**
 * P4-05：/content/detail/:id 专属内容详情页。
 * id 域一致：route.params.id（article id）按名直传 getArticleDetail，
 * 不做任何伪造映射；数据只走内容中心门面，四态真实不造假成功。
 */
const route = useRoute()
const articleId = computed(() => String(route.params.id ?? ''))
// R1-C/F3：审核列表来自 document 域，详情入口以 source=document 标记；
// 门面仅有 article 详情端点，此处诚实标注域差异，不伪造 article/document 映射。
const isDocumentSource = computed(() => String(route.query.source ?? '') === 'document')

const detailQuery = useQuery({
  queryKey: computed(() => ['r21', 'content', 'detail', articleId.value]),
  enabled: computed(() => !!articleId.value),
  queryFn: async () => {
    const response: any = await contentCenterService.getArticleDetail(articleId.value)
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})

const detail = computed<Record<string, unknown>>(() => detailQuery.data.value ?? {})
const loadError = computed(() => {
  const e = detailQuery.error.value
  return e instanceof Error ? e.message : ''
})
const isLoading = computed(() => detailQuery.isLoading.value)
const isEmpty = computed(() => !isLoading.value && !loadError.value &&
  Object.keys(detail.value).length === 0)

function reload(): void { void detailQuery.refetch() }

/**
 * R485：审核轨迹读端只在 document 域可见（article 域没有审计表，不伪造）。
 * 端点 GET /document/{id}/review/audit 与详情页共用 route.params.id（document 域同一 id）；
 * 门面 guardEnvelope 已把 type=error 转成 ApiError，这里再兜一层信封检查，
 * 保证错误分支显示后端真实原因，绝不把失败渲染成空列表成功态。
 */
const auditQuery = useQuery({
  queryKey: computed(() => ['r485', 'content', 'review-audit', articleId.value]),
  enabled: computed(() => !!articleId.value && isDocumentSource.value),
  queryFn: async () => {
    const response: any = await contentCenterService.getReviewAudit(articleId.value)
    if (String(response?.type ?? '') === 'error') {
      throw new Error(String(response?.message ?? response?.prompt ?? '审核轨迹加载失败'))
    }
    const list = response?.data?.data ?? response?.data ?? response
    return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
  },
})

const auditRows = computed<Record<string, unknown>[]>(() =>
  Array.isArray(auditQuery.data.value) ? auditQuery.data.value : [])
const auditError = computed(() => {
  const e = auditQuery.error.value
  return e instanceof Error ? e.message : ''
})
const auditLoading = computed(() => isDocumentSource.value && auditQuery.isLoading.value)
const auditEmpty = computed(() => !auditLoading.value && !auditError.value && auditRows.value.length === 0)
const AUDIT_ACTION_LABELS: Record<string, string> = { publish: '发布', cancel: '撤回' }
const AUDIT_ACTION_TONES: Record<string, string> = { publish: 'success', cancel: 'danger' }
function auditAction(row: Record<string, unknown>): string { return String(row.action ?? '').toLowerCase() }
function reloadAudit(): void { void auditQuery.refetch() }
</script>

<template>
  <div class="content-detail page-shell" data-testid="content-detail-view">
    <header class="detail-hero o2-card">
      <div>
        <h1>内容中心 · 文档详情</h1>
        <p>文档概要 / 正文数据 / 可用操作</p>
        <p v-if="isDocumentSource" class="domain-note" role="note">
          本条来自内容审核列表（document 域）。当前详情接口按文章（article）维度读取；若正文与审核文档不一致，请以文档列表为准。
        </p>
      </div>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="o2-btn o2-btn--ghost" @click="reload">重试</button>
    </div>

    <p v-else-if="isLoading" class="state" role="status">加载中...</p>

    <p v-else-if="isEmpty" class="state" role="status">暂无内容（—）</p>

    <div v-else class="content-detail-body">
      <section class="o2-card summary-section" role="region" aria-label="文档概要">
        <h2>文档概要</h2>
        <dl class="kv">
          <dt>标题</dt><dd>{{ String(detail.title ?? detail.name ?? '—') }}</dd>
          <dt>栏目</dt><dd>{{ String(detail.category ?? detail.column ?? '—') }}</dd>
          <dt>更新人</dt><dd>{{ String(detail.editor ?? detail.updater ?? '—') }}</dd>
          <dt>更新时间</dt><dd>{{ String(detail.updateTime ?? detail.time ?? '—') }}</dd>
        </dl>
      </section>

      <section class="o2-card body-section" role="region" aria-label="正文/数据">
        <h2>正文/数据</h2>
        <div class="detail-content">{{ String(detail.content ?? detail.body ?? '—') }}</div>
      </section>

      <section
        v-if="isDocumentSource"
        class="o2-card audit-section"
        role="region"
        aria-label="审核轨迹"
        data-testid="review-audit-trail"
      >
        <div class="o2-panel-head">
          <h2>审核轨迹</h2>
          <span class="o2-panel-head__meta">{{ auditRows.length }} 条记录</span>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reloadAudit">刷新轨迹</button>
        </div>
        <p v-if="auditLoading" class="state" role="status">审核轨迹加载中...</p>
        <div v-else-if="auditError" class="state error-state" role="alert">
          {{ auditError }}
          <button type="button" class="o2-btn o2-btn--ghost" @click="reloadAudit">重试</button>
        </div>
        <p v-else-if="auditEmpty" class="state" role="status">暂无审核记录</p>
        <ul v-else class="audit-list">
          <li v-for="row in auditRows" :key="String(row.id ?? '')" class="audit-item" data-testid="review-audit-item">
            <StatusTag :status="auditAction(row)" :label-map="AUDIT_ACTION_LABELS" :tone-map="AUDIT_ACTION_TONES" />
            <p class="audit-opinion">{{ String(row.opinion ?? '（无审核意见）') }}</p>
            <p class="audit-meta">
              操作人：{{ String(row.operatorName ?? row.operator ?? '—') }} · 时间：{{ String(row.createTime ?? '—') }}
            </p>
          </li>
        </ul>
      </section>

      <section class="o2-card actions-section" role="region" aria-label="操作">
        <h2>操作</h2>
        <button type="button" class="o2-btn o2-btn--ghost" @click="reload">刷新</button>
        <router-link class="o2-btn o2-btn--ghost" :to="'/content/documents'">返回文档列表</router-link>
      </section>
    </div>
  </div>
</template>

<style scoped>
/* 布局胶水；卡片/徽标/令牌一律消费 o2-design.css 共享原语，不新造配色。 */
.audit-section { margin-bottom: var(--space-3); }
.audit-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--space-2); }
.audit-item { padding: var(--space-3); border: 1px solid var(--hairline); border-radius: var(--radius-sm); }
.audit-opinion { margin: var(--space-2) 0; color: var(--ink); }
.audit-meta { margin: 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
</style>
