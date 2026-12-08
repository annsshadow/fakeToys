<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { PageHeader, NoticeBar, EmptyState, AsyncState, Pagination, StatusTag } from '@oa4rust/ui'
const keyword = ref(''); const appliedKeyword = ref(''); const selectedCategory = ref('')
const favoriteOnly = ref(false); const selectedDocId = ref(''); const page = ref(1); const pageSize = ref(20)
function asRows(value: unknown): Record<string, unknown>[] { const list = (value as any)?.data?.data ?? (value as any)?.data ?? value; return Array.isArray(list) ? (list as Record<string, unknown>[]) : [] }
const listQuery = useQuery({ queryKey: ['r7', 'content', 'documents'], queryFn: async () => asRows(await contentCenterService.listDocuments()) })
const documents = computed(() => listQuery.data.value ?? [])
const filteredDocuments = computed(() => {
  const kw = appliedKeyword.value.trim().toLowerCase()
  return documents.value.filter((doc) => {
    const matchKw = !kw || String(doc.title ?? doc.name ?? '').toLowerCase().includes(kw)
    const matchCat = !selectedCategory.value || String(doc.categoryId ?? '') === selectedCategory.value
    const matchFav = !favoriteOnly.value || Boolean(doc.favorite ?? doc.collect)
    return matchKw && matchCat && matchFav
  })
})
const pagedDocuments = computed(() => filteredDocuments.value.slice((page.value - 1) * pageSize.value, page.value * pageSize.value))
const categories = computed(() => { const set = new Set<string>(); documents.value.forEach((doc) => { const c = String(doc.categoryId ?? ''); if (c) set.add(c) }); return [...set] })
const detailQuery = useQuery({
  queryKey: computed(() => ['r7', 'content', 'article', selectedDocId.value]),
  enabled: computed(() => !!selectedDocId.value),
  queryFn: async () => { const response: any = await contentCenterService.getArticleDetail(selectedDocId.value); return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown> },
})
const documentDetail = computed(() => (selectedDocument.value ?? detailQuery.data.value ?? {}) as Record<string, unknown>)
const selectedDocument = computed(() => documents.value.find((doc) => String(doc.id ?? doc.articleId ?? '') === selectedDocId.value) ?? null)
const loadError = computed(() => { const e = listQuery.error.value ?? detailQuery.error.value; return e instanceof Error ? e.message : '' })
function reload(): void { void listQuery.refetch() }
function onSearch(): void { appliedKeyword.value = keyword.value.trim(); page.value = 1 }
function selectDocument(doc: Record<string, unknown>): void { selectedDocId.value = String(doc.id ?? doc.articleId ?? '') }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
</script>
<template>
  <div class="page-shell content-documents" data-testid="content-documents-view">
    <PageHeader title="内容中心 · 文档" subtitle="文档列表 + 搜索 / 栏目 / 收藏筛选 + 同页详情" />
    <NoticeBar tone="info" text="检索仅对已加载文档做前端过滤；未加载字段统一显示「—」。" />
    <AsyncState :loading="listQuery.isLoading.value" :error="loadError" @retry="reload">
      <div class="content-master-detail">
      <section class="o2-card list-panel" data-testid="content-document-list">
        <h2>文档列表</h2>
        <form class="search-form" @submit.prevent="onSearch">
          <label class="sr-only" for="content-q">搜索标题</label>
          <input id="content-q" v-model="keyword" aria-label="搜索文档标题" placeholder="搜索标题" />
          <button type="submit" class="o2-btn o2-btn--primary o2-btn--sm">搜索</button>
        </form>
        <label class="filter-label" for="content-cat">栏目</label>
        <select id="content-cat" v-model="selectedCategory" aria-label="按栏目筛选"><option value="">全部栏目</option><option v-for="c in categories" :key="c" :value="c">{{ c }}</option></select>
        <label class="filter-label"><input type="checkbox" v-model="favoriteOnly" aria-label="仅看收藏" /> 仅看收藏</label>
        <EmptyState v-if="filteredDocuments.length === 0" title="暂无文档" description="调整检索条件后重试" />
        <div v-else class="o2-table-wrap">
          <table class="o2-table doc-table">
            <thead><tr><th>标题</th><th>栏目</th><th>更新人</th><th>时间</th><th>收藏</th></tr></thead>
            <tbody>
              <tr v-for="doc in pagedDocuments" :key="String(doc.id ?? doc.articleId ?? '')" data-testid="content-document-row" @click="selectDocument(doc)">
                <td class="o2-cell-strong">{{ String(doc.title ?? doc.name ?? '—') }}</td>
                <td>{{ String(doc.categoryId ?? '—') }}</td>
                <td>{{ String(doc.authorId ?? '—') }}</td>
                <td>{{ String(doc.createTime ?? '—') }}</td>
                <td><StatusTag :status="doc.favorite ?? doc.collect ? '已收藏' : ''" :labelMap="{ '已收藏': '已收藏' }" /></td>
              </tr>
            </tbody>
          </table>
        </div>
        <Pagination :page="page" :page-size="pageSize" :total="filteredDocuments.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
      </section>
      <section v-if="selectedDocId" class="o2-card detail-panel" data-testid="content-document-detail">
        <h2>文档详情</h2>
        <router-link class="detail-link o2-cta-link" :to="'/content/detail/' + selectedDocId">打开完整详情 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
        <p v-if="detailQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="detailQuery.isError.value" class="state error-state" role="alert">详情加载失败</p>
        <dl v-else class="kv o2-kv">
          <dt>标题</dt><dd>{{ String(documentDetail.title ?? '—') }}</dd>
          <dt>栏目</dt><dd>{{ String(documentDetail.categoryId ?? '—') }}</dd>
          <dt>状态</dt><dd>{{ String(documentDetail.status ?? '—') }}</dd>
          <dt>创建人</dt><dd>{{ String(documentDetail.creator ?? '—') }}</dd>
          <dt>时间</dt><dd>{{ String(documentDetail.create_time ?? '—') }}</dd>
          <dt>内容</dt><dd>{{ String(documentDetail.content ?? '—') }}</dd>
        </dl>
      </section>
      </div>
    </AsyncState>
  </div>
</template>
<style scoped>
.content-master-detail { display: grid; grid-template-columns: repeat(auto-fit, minmax(280px, 1fr)); gap: var(--space-3); align-items: start; }
.search-form,.filter-label { display: flex; gap: 8px; margin: 8px 0; flex-wrap: wrap; }
.kv { display: grid; grid-template-columns: 84px 1fr; gap: 4px 10px; }
.detail-link { display: inline-block; margin: 8px 0; font-size: 13px; }
</style>
