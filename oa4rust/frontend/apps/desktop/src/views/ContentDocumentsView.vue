<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery } from '@tanstack/vue-query'
import { computed, ref } from 'vue'

/** P4-01：文档列表 + 检索四件套（搜索/栏目/收藏/点开）+ 同页详情，数据全走内容中心门面。 */
const keyword = ref('')
const appliedKeyword = ref('')
const selectedCategory = ref('')
const favoriteOnly = ref(false)
const selectedDocId = ref('')

function asRows(value: unknown): Record<string, unknown>[] {
  const list = (value as any)?.data?.data ?? (value as any)?.data ?? value
  return Array.isArray(list) ? (list as Record<string, unknown>[]) : []
}

const listQuery = useQuery({
  queryKey: ['r7', 'content', 'documents'],
  queryFn: async () => {
    const response: any = await contentCenterService.listDocuments()
    return asRows(response)
  },
})
const documents = computed(() => listQuery.data.value ?? [])

// 检索四件套的真实消费点：搜索词、栏目、收藏共同决定列表。
const filteredDocuments = computed(() => {
  const kw = appliedKeyword.value.trim().toLowerCase()
  return documents.value.filter((doc) => {
    const matchKw = !kw || String(doc.title ?? doc.name ?? '').toLowerCase().includes(kw)
    const matchCat = !selectedCategory.value || String(doc.category ?? doc.column ?? '') === selectedCategory.value
    const matchFav = !favoriteOnly.value || Boolean(doc.favorite ?? doc.collect)
    return matchKw && matchCat && matchFav
  })
})

const categories = computed(() => {
  const set = new Set<string>()
  documents.value.forEach((doc) => {
    const c = String(doc.category ?? doc.column ?? '')
    if (c) set.add(c)
  })
  return [...set]
})

const detailQuery = useQuery({
  queryKey: computed(() => ['r7', 'content', 'article', selectedDocId.value]),
  enabled: computed(() => !!selectedDocId.value),
  queryFn: async () => {
    const response: any = await contentCenterService.getArticleDetail(selectedDocId.value)
    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>
  },
})
const documentDetail = computed(() => detailQuery.data.value ?? null)
const loadError = computed(() => {
  const e = listQuery.error.value ?? detailQuery.error.value
  return e instanceof Error ? e.message : ''
})
function reload(): void { void listQuery.refetch() }
function onSearch(): void {
  appliedKeyword.value = keyword.value.trim()
}
function selectDocument(doc: Record<string, unknown>): void {
  selectedDocId.value = String(doc.id ?? doc.articleId ?? '')
}
</script>

<template>
  <div class="content-documents ai-page" data-testid="content-documents-view">
    <header class="detail-hero ai-panel glass-card">
      <div>
        <h1>内容中心 · 文档</h1>
        <p>文档列表 + 搜索 / 栏目 / 收藏筛选 + 同页详情</p>
      </div>
    </header>

    <div v-if="loadError" class="state error-state" role="alert">
      {{ loadError }}
      <button type="button" class="btn-sm" @click="reload">重试</button>
    </div>

    <div v-else class="content-master-detail">
      <section class="glass-card list-panel" data-testid="content-document-list">
        <h2>文档列表</h2>
        <form class="search-form" @submit.prevent="onSearch">
          <label class="sr-only" for="content-q">搜索标题</label>
          <input id="content-q" v-model="keyword" aria-label="搜索文档标题" placeholder="搜索标题" />
          <button type="submit" class="btn-sm">搜索</button>
        </form>
        <label class="filter-label" for="content-cat">栏目</label>
        <select id="content-cat" v-model="selectedCategory" aria-label="按栏目筛选">
          <option value="">全部栏目</option>
          <option v-for="c in categories" :key="c" :value="c">{{ c }}</option>
        </select>
        <label class="filter-label">
          <input type="checkbox" v-model="favoriteOnly" aria-label="仅看收藏" />
          仅看收藏
        </label>
        <p v-if="listQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="filteredDocuments.length === 0" class="state">暂无文档</p>
        <table v-else class="doc-table">
          <thead>
            <tr><th>标题</th><th>栏目</th><th>更新人</th><th>时间</th><th>收藏</th></tr>
          </thead>
          <tbody>
            <tr v-for="doc in filteredDocuments" :key="String(doc.id ?? doc.articleId ?? '')" data-testid="content-document-row" @click="selectDocument(doc)">
              <td>{{ String(doc.title ?? doc.name ?? '—') }}</td>
              <td>{{ String(doc.category ?? doc.column ?? '—') }}</td>
              <td>{{ String(doc.editor ?? doc.updater ?? '—') }}</td>
              <td>{{ String(doc.updateTime ?? doc.time ?? '—') }}</td>
              <td>{{ doc.favorite ?? doc.collect ? '已收藏' : '—' }}</td>
            </tr>
          </tbody>
        </table>
      </section>

      <section v-if="selectedDocId" class="glass-card detail-panel" data-testid="content-document-detail">
        <h2>文档详情</h2>
        <router-link class="detail-link" :to="'/app/content/detail/' + selectedDocId">打开完整详情</router-link>
        <p v-if="detailQuery.isLoading.value" class="state">加载中...</p>
        <p v-else-if="detailQuery.isError.value" class="state error-state" role="alert">详情加载失败</p>
        <dl v-else-if="documentDetail" class="kv">
          <dt>标题</dt><dd>{{ String(documentDetail.title ?? '—') }}</dd>
          <dt>栏目</dt><dd>{{ String(documentDetail.category ?? '—') }}</dd>
          <dt>内容</dt><dd>{{ String(documentDetail.content ?? '—') }}</dd>
        </dl>
      </section>
    </div>
  </div>
</template>

<style scoped>
.content-master-detail { display: grid; grid-template-columns: minmax(280px, 1fr) minmax(260px, 1fr); gap: 12px; align-items: start; }
.search-form { display: flex; gap: 8px; margin: 8px 0; }
.filter-label { margin-right: 12px; font-size: 13px; }
.doc-table { width: 100%; border-collapse: collapse; }
.doc-table th, .doc-table td { text-align: left; padding: 6px 8px; border-bottom: 1px solid var(--line, #ddd); }
.doc-table tbody tr { cursor: pointer; }
.kv { display: grid; grid-template-columns: 84px 1fr; gap: 4px 10px; }
.detail-link { display: inline-block; margin: 8px 0; font-size: 13px; }
</style>
