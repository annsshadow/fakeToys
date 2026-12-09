<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, StatusTag, Pagination } from '@oa4rust/ui'
import { requireSuccess } from './envelopeGuard'
const keyword = ref(''); const appliedKeyword = ref(''); const selectedDocument = ref<Record<string, unknown> | null>(null); const page = ref(1); const pageSize = ref(20)
function asRows(value: unknown): Record<string, unknown>[] { const list = (value as any)?.data?.data ?? (value as any)?.data ?? value; return Array.isArray(list) ? (list as Record<string, unknown>[]) : [] }
const listQuery = useQuery({ queryKey: computed(() => ['r7', 'content', 'documents', page.value, pageSize.value]), queryFn: async () => requireSuccess(await contentCenterService.listDocuments()) })
const rows = computed(() => asRows(listQuery.data.value))
const filtered = computed(() => { const kw = appliedKeyword.value.trim().toLowerCase(); return kw ? rows.value.filter((d) => String(d.title ?? '').toLowerCase().includes(kw)) : rows.value })
const selectedId = computed(() => String(selectedDocument.value?.id ?? selectedDocument.value?.articleId ?? ''))
const detailQuery = useQuery({
  queryKey: computed(() => ['r7', 'content', 'document', selectedId.value]),
  enabled: computed(() => !!selectedId.value),
  queryFn: async () => requireSuccess(await contentCenterService.getArticleDetail(selectedId.value)) as Record<string, unknown>,
})
// 详情接口为真值来源：列表行仅用于选中态，不覆盖详情字段。
const documentDetail = computed<Record<string, unknown>>(() => (detailQuery.data.value ?? selectedDocument.value ?? {}) as Record<string, unknown>)
const loadError = computed(() => { const e: any = listQuery.error.value; return e instanceof Error ? e.message : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r7', 'content'] }) }
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
function clearKeyword(): void { keyword.value = ''; appliedKeyword.value = ''; page.value = 1 }
function selectDocument(row: Record<string, unknown>): void { selectedDocument.value = row }
function closeDocument(): void { selectedDocument.value = null }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
</script>
<template>
  <div class="page-shell content-documents" data-testid="content-documents-view">
    <PageHeader title="内容中心 · 文档阅读" subtitle="看全量文档清单 → 点选行展开详情，详情以文档接口真值为准" />
    <NoticeBar tone="info" text="列表与详情字段缺失时显示「—」；详情失败如实提示并可重试。" />
    <AsyncState :loading="listQuery.isLoading.value" :error="loadError" @retry="reload">
      <section class="o2-card list-panel" data-testid="content-document-list">
        <div class="o2-panel-head">
          <h2>文档清单</h2>
          <span class="o2-panel-head__meta">共 {{ filtered.length }} 篇</span>
        </div>
        <form class="o2-searchbar" @submit.prevent="onSearch">
          <span class="o2-searchbar__field">
            <label class="o2-searchbar__label" for="doc-q">搜索标题</label>
            <input id="doc-q" v-model="keyword" aria-label="搜索文档标题" placeholder="搜索文档标题" />
          </span>
          <span class="o2-searchbar__actions">
            <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
            <button v-if="appliedKeyword" type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="clearKeyword">清除筛选</button>
          </span>
        </form>
        <EmptyState v-if="filtered.length === 0" title="暂无文档" description="当前条件下没有可见文档" />
        <div v-else class="o2-table-wrap">
          <table class="o2-table doc-table">
            <thead><tr><th>标题</th><th>栏目</th><th>提交人</th><th>创建时间</th><th>状态</th><th>操作</th></tr></thead>
            <tbody>
              <tr v-for="(d, i) in filtered" :key="String(d.id ?? d.articleId ?? i)" data-testid="content-document-row" :class="{ selected: selectedDocument === d }" @click="selectDocument(d)">
                <td class="o2-cell-strong">{{ String(d.title ?? '—') }}</td>
                <td>{{ String(d.categoryId ?? d.category_id ?? d.categoryName ?? '—') }}</td>
                <td>{{ String(d.creator ?? '—') }}</td>
                <td>{{ String(d.create_time ?? d.createTime ?? '—') }}</td>
                <td><StatusTag :status="String(d.status ?? '')" /></td>
                <td class="o2-cell-actions"><router-link class="o2-cta-link" :to="'/content/detail/' + String(d.id ?? d.articleId ?? '') + '?source=document'">查看详情 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link></td>
              </tr>
            </tbody>
          </table>
        </div>
        <Pagination :page="page" :page-size="pageSize" :total="filtered.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </section>
      <div v-if="selectedDocument" class="o2-drawer-backdrop" @click="closeDocument"></div>
      <section v-if="selectedDocument" class="o2-card o2-drawer-panel detail-panel" data-testid="content-document-detail" role="dialog" aria-label="文档详情">
        <button type="button" class="o2-drawer-close" aria-label="关闭文档详情" @click="closeDocument">×</button>
        <div class="o2-panel-head">
          <h2>文档详情</h2>
          <span class="o2-panel-head__meta">{{ selectedId }}</span>
        </div>
        <p v-if="detailQuery.isLoading.value" class="state" role="status">加载中...</p>
        <p v-else-if="detailQuery.isError.value" class="state error-state" role="alert">{{ detailQuery.error.value?.message ?? '详情加载失败，请重试' }}</p>
        <dl v-else class="kv o2-kv">
          <dt>标题</dt><dd>{{ String(documentDetail.title ?? '—') }}</dd>
          <dt>栏目</dt><dd>{{ String(documentDetail.categoryId ?? documentDetail.category_id ?? documentDetail.categoryName ?? '—') }}</dd>
          <dt>提交人</dt><dd>{{ String(documentDetail.creator ?? '—') }}</dd>
          <dt>创建时间</dt><dd>{{ String(documentDetail.create_time ?? '—') }}</dd>
          <dt>状态</dt><dd>{{ String(documentDetail.status ?? '—') }}</dd>
        </dl>
      </section>
    </AsyncState>
  </div>
</template>
<style scoped>
/* 布局胶水；检索条 / 表格 / 抽屉头一律消费 o2-design.css 共享原语。 */
.list-panel { margin-bottom: var(--space-3); }
.doc-table tbody tr { cursor: pointer; }
.doc-table tbody tr.selected { background: var(--brand-soft); box-shadow: inset 3px 0 0 var(--brand); }
.error-state { color: var(--color-error); }
</style>
