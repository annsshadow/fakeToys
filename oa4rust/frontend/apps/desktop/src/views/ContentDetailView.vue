<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { StatusTag } from '@oa4rust/ui'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { formatBusinessDateTime } from '../utils/date'

/**
 * P4-05：/content/detail/:id 专属内容详情页。
 * id 域一致：route.params.id 按名直传内容中心门面，不做任何伪造映射；
 * article 域走 getArticleDetail，source=document 时走 document 域 getDocumentDetail；
 * 数据只走内容中心门面，四态真实不造假成功。
 */
const route = useRoute()
const articleId = computed(() => String(route.params.id ?? ''))
// R1-C/F3：审核列表来自 document 域，详情入口以 source=document 标记；
// 两域 id 语义不同，queryKey 按域区分，不伪造 article/document 映射。
const isDocumentSource = computed(() => String(route.query.source ?? '') === 'document')

const detailQuery = useQuery({
  queryKey: computed(() => ['r21', 'content', 'detail', isDocumentSource.value ? 'document' : 'article', articleId.value]),
  enabled: computed(() => !!articleId.value),
  queryFn: async () => {
    // source=document：document 域真实详情（GET /document/{id}，后端带归属门）；
    // 其余保持 article 域原行为。两域 id 语义不同，queryKey 已按域区分。
    const response: any = isDocumentSource.value
      ? await contentCenterService.getDocumentDetail(articleId.value)
      : await contentCenterService.getArticleDetail(articleId.value)
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})

const detail = computed<Record<string, unknown>>(() => detailQuery.data.value ?? {})
// document 域状态是真实行字段（draft/published）；缺值时显示占位，不自造状态。
const documentStatus = computed(() => String(detail.value.status ?? '').trim().toLowerCase())
const loadError = computed(() => {
  const e = detailQuery.error.value
  return e instanceof Error ? e.message : ''
})
const isLoading = computed(() => detailQuery.isLoading.value)
// document 域的审核轨迹是独立查询：详情载荷为空时也不能把整页判成「暂无内容」而吞掉轨迹区；
// 真实不存在由后端 error 信封进入错误态（type=error → ApiError）。
const isEmpty = computed(() => !isLoading.value && !loadError.value &&
  !isDocumentSource.value && Object.keys(detail.value).length === 0)

function reload(): void { void detailQuery.refetch() }

/**
 * R485：审核轨迹读端只在 document 域可见（article 域没有审计表，不伪造）。
 * 端点 GET /document/{id}/review/audit 与详情页共用 route.params.id（document 域同一 id）；
 * 门面 guardEnvelope 已把 type=error 转成 ApiError，这里再兜一层信封检查，
 * 保证错误分支显示后端真实原因，绝不把失败渲染成空列表成功态。
 */
const auditPage = ref(1)
const auditSize = ref(20)
// 切换文档必须复位轨迹页码，不能把上一份文档的页码带到新文档。
watch(articleId, () => { auditPage.value = 1 })
const auditQuery = useQuery({
  queryKey: computed(() => ['r485', 'content', 'review-audit', articleId.value, auditPage.value, auditSize.value]),
  enabled: computed(() => !!articleId.value && isDocumentSource.value),
  queryFn: async () => {
    const response: any = await contentCenterService.getReviewAudit(articleId.value, {
      page: auditPage.value,
      size: auditSize.value,
    })
    if (String(response?.type ?? '') === 'error') {
      throw new Error(String(response?.message ?? response?.prompt ?? '审核轨迹加载失败'))
    }
    const list = response?.data?.data ?? response?.data ?? response
    const rows = Array.isArray(list) ? (list as Record<string, unknown>[]) : (Array.isArray(response) ? (response as Record<string, unknown>[]) : [])
    const total = Number(response?.count ?? response?.data?.count ?? rows.length)
    return { rows, total }
  },
})

const auditRows = computed<Record<string, unknown>[]>(() => auditQuery.data.value?.rows ?? [])
const auditTotal = computed<number>(() => auditQuery.data.value?.total ?? auditRows.value.length)
const auditTotalPages = computed<number>(() => Math.max(1, Math.ceil(auditTotal.value / auditSize.value)))
function prevAuditPage(): void { if (auditPage.value > 1) auditPage.value -= 1 }
function nextAuditPage(): void { if (auditPage.value < auditTotalPages.value) auditPage.value += 1 }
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
          本条来自内容审核列表；若正文与审核文档不一致，请以审核列表为准。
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
          <dt>标题</dt><dd>{{ String(detail.title ?? detail.name ?? '').trim() ? String(detail.title ?? detail.name ?? '') : '未命名文档' }}</dd>
          <dt>栏目</dt><dd>{{ String(detail.category_name ?? detail.category ?? detail.column ?? '').trim() || '—' }}</dd>
          <dt>更新人</dt><dd>{{ isDocumentSource ? '—' : String(detail.editor ?? detail.updater ?? '—') }}</dd>
          <dt>更新时间</dt><dd>{{ isDocumentSource ? '—' : (detail.updateTime || detail.time ? formatBusinessDateTime(detail.updateTime || detail.time) : '—') }}</dd>
          <dt v-if="isDocumentSource">状态</dt>
          <dd v-if="isDocumentSource"><StatusTag v-if="documentStatus" :status="documentStatus" /><span v-else>—</span></dd>
          <dt v-if="isDocumentSource">创建时间</dt>
          <dd v-if="isDocumentSource">{{ detail.create_time || detail.createTime ? formatBusinessDateTime(detail.create_time || detail.createTime) : '—' }}</dd>
          <dt v-if="isDocumentSource">发布时间</dt>
          <dd v-if="isDocumentSource">{{ detail.publish_time ? formatBusinessDateTime(detail.publish_time) : (detail.publishTime ? formatBusinessDateTime(detail.publishTime) : '—') }}</dd>
        </dl>
        <p v-if="isDocumentSource" class="domain-note" role="note" data-testid="document-update-note">
          文档库不记录更新人与更新时间；如需审计请查看下方审核轨迹。
          <span v-if="detail.updateTime || detail.time" class="note-extra">接口本次返回时间：{{ formatBusinessDateTime(detail.updateTime || detail.time) }}（非文档库记录值）。</span>
        </p>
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
          <span class="o2-panel-head__meta">{{ auditTotal }} 条记录</span>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="auditPage <= 1" @click="prevAuditPage">上一页</button>
          <span>{{ auditPage }} / {{ auditTotalPages }}</span>
          <button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" :disabled="auditPage >= auditTotalPages" @click="nextAuditPage">下一页</button>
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
              操作人：{{ String(row.operatorName ?? row.operator ?? '—') }} · 时间：{{ row.createTime ? formatBusinessDateTime(row.createTime) : '—' }}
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
