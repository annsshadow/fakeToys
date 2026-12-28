<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<template>
  <div class="search-view page-shell" data-testid="search-business-view">
    <div class="view-header o2-card search-header" data-testid="search-header">
      <div><h1>全局搜索</h1><p class="subtitle">跨查询设计与查询视图的统一检索，并已接入文档、流程与组织</p></div>
    </div>
    <div class="search-panel o2-card" data-testid="search-panel">
      <form class="search-form o2-searchbar" @submit.prevent="doSearch" data-testid="search-form">
        <span class="o2-searchbar__field">
          <label class="o2-searchbar__label" for="global-search-q">搜索关键词</label>
          <input id="global-search-q" v-model="query" type="search" placeholder="搜索文档、流程、组织..." class="search-input-lg" aria-label="搜索关键词" />
        </span>
        <span class="o2-searchbar__actions">
          <button type="submit" class="btn-search o2-btn o2-btn--primary">🔍 搜索</button>
        </span>
      </form>
      <div v-if="loading" class="loading-state" data-testid="search-loading-skeleton">
        <p>搜索中...</p>
        <span class="ai-skeleton-line"></span><span class="ai-skeleton-line"></span><span class="ai-skeleton-line"></span>
      </div>
      <ListLoadError v-else-if="results.length === 0 && searchError" mode="empty" :message="searchError" @retry="doSearch" />
      <div v-else-if="results.length===0&&queried" class="empty-state"><p>未找到结果，请尝试其它关键词</p></div>
      <div v-else-if="results.length>0" class="results" data-testid="search-results">
        <ListLoadError v-if="searchError" mode="banner" :message="searchError" @retry="doSearch" />
        <div class="result-summary" data-testid="search-result-summary">
          <span class="rs-total">共 {{ results.length }} 条</span>
          <span class="rs-domains">文档 {{ countOf('doc') }} · 流程 {{ countOf('process') }} · 组织 {{ countOf('org') }} · 设计 {{ countOf('design') }} · 视图 {{ countOf('view') }}</span>
        </div>
        <p class="result-limit-note" role="note" data-testid="search-limit-note">每个来源最多返回前 {{ SEARCH_PER_DOMAIN_LIMIT }} 条；结果不全时请细化关键词。</p>
        <div class="result-tabs" role="tablist" aria-label="结果分类" data-testid="search-results-tabs">
          <details class="result-tab" open>
            <summary role="tab">全部结果</summary>
            <ul class="result-list">
              <li v-for="r in results" :key="r.id" class="result-item" role="button" tabindex="0" @click="openResult(r)" @keydown.enter.prevent="openResult(r)" @keydown.space.prevent="openResult(r)">
                <div class="ri-icon">{{ r.type==='doc'?'📄':r.type==='process'?'⚡':r.type==='org'?'🏢':'📋' }}</div>
                <div class="ri-body"><div class="ri-title">{{ r.title }}</div><div v-if="r.desc" class="ri-desc">{{ r.desc }}</div></div>
              </li>
            </ul>
          </details>
          <details class="result-tab">
            <summary role="tab">文档</summary>
            <p v-if="atLimit('doc')" class="tab-limit-hint" role="note" data-testid="tab-limit-doc">文档 {{ countOf('doc') }}（已达上限）</p>
            <ul class="result-list">
              <li v-for="r in results.filter(x=>x.type==='doc')" :key="r.id" class="result-item" role="button" tabindex="0" @click="openResult(r)" @keydown.enter.prevent="openResult(r)" @keydown.space.prevent="openResult(r)">
                <div class="ri-icon">📄</div>
                <div class="ri-body"><div class="ri-title">{{ r.title }}</div><div v-if="r.desc" class="ri-desc">{{ r.desc }}</div></div>
              </li>
            </ul>
          </details>
          <details class="result-tab">
            <summary role="tab">流程</summary>
            <p v-if="atLimit('process')" class="tab-limit-hint" role="note" data-testid="tab-limit-process">流程 {{ countOf('process') }}（已达上限）</p>
            <ul class="result-list">
              <li v-for="r in results.filter(x=>x.type==='process')" :key="r.id" class="result-item" role="button" tabindex="0" @click="openResult(r)" @keydown.enter.prevent="openResult(r)" @keydown.space.prevent="openResult(r)">
                <div class="ri-icon">⚡</div>
                <div class="ri-body"><div class="ri-title">{{ r.title }}</div><div v-if="r.desc" class="ri-desc">{{ r.desc }}</div></div>
              </li>
            </ul>
          </details>
          <details class="result-tab">
            <summary role="tab">组织</summary>
            <p v-if="atLimit('org')" class="tab-limit-hint" role="note" data-testid="tab-limit-org">组织 {{ countOf('org') }}（已达上限）</p>
            <ul class="result-list">
              <li v-for="r in results.filter(x=>x.type==='org')" :key="r.id" class="result-item" role="button" tabindex="0" @click="openResult(r)" @keydown.enter.prevent="openResult(r)" @keydown.space.prevent="openResult(r)">
                <div class="ri-icon">🏢</div>
                <div class="ri-body"><div class="ri-title">{{ r.title }}</div><div v-if="r.desc" class="ri-desc">{{ r.desc }}</div></div>
              </li>
            </ul>
          </details>
          <details class="result-tab">
            <summary role="tab">查询设计</summary>
            <p v-if="atLimit('design')" class="tab-limit-hint" role="note" data-testid="tab-limit-design">查询设计 {{ countOf('design') }}（已达上限）</p>
            <ul class="result-list">
              <li v-for="r in results.filter(x=>x.type==='design')" :key="r.id" class="result-item" role="button" tabindex="0" @click="openResult(r)" @keydown.enter.prevent="openResult(r)" @keydown.space.prevent="openResult(r)">
                <div class="ri-icon">📐</div>
                <div class="ri-body"><div class="ri-title">{{ r.title }}</div><div v-if="r.desc" class="ri-desc">{{ r.desc }}</div></div>
              </li>
            </ul>
          </details>
          <details class="result-tab">
            <summary role="tab">查询视图</summary>
            <p v-if="atLimit('view')" class="tab-limit-hint" role="note" data-testid="tab-limit-view">查询视图 {{ countOf('view') }}（已达上限）</p>
            <ul class="result-list">
              <li v-for="r in results.filter(x=>x.type==='view')" :key="r.id" class="result-item" role="button" tabindex="0" @click="openResult(r)" @keydown.enter.prevent="openResult(r)" @keydown.space.prevent="openResult(r)">
                <div class="ri-icon">📊</div>
                <div class="ri-body"><div class="ri-title">{{ r.title }}</div><div v-if="r.desc" class="ri-desc">{{ r.desc }}</div></div>
              </li>
            </ul>
          </details>
        </div>
      </div>
      <div v-else class="empty-state"><p>输入关键词开始搜索</p><p class="empty-hint">试试“请假”、“文件”或同事姓名，快速定位业务上下文</p></div>
    </div>
  </div>
</template>
<script setup lang="ts">
import { ref } from 'vue'
import { useRouter } from 'vue-router'
import { searchService } from '../../../../packages/apis/src/domainFacades'
// biome-ignore lint/correctness/noUnusedImports: Vue templates consume component imports.
import ListLoadError from './ListLoadError.vue'
import { describeListError } from './listQuery'
import { createSearchRunner } from './searchRunner'

const query = ref('')
const results = ref<any[]>([])
const loading = ref(false)
const queried = ref(false)
const searchError = ref('')
const router = useRouter()
// R145：连续按回车/连点搜索时旧请求会晚到，这里只让最后一次结果落地。
const searchRun = createSearchRunner()
// 对齐后端 queryview_search 的默认 limit：每个来源最多返回 20 条且不返回总数
//（oa4rust/backend/crates/cms_assemble_control/src/lib.rs 五域各 LIMIT $2，默认 20、clamp 1..200）。
const SEARCH_PER_DOMAIN_LIMIT = 20
async function doSearch() {
  if (!query.value.trim()) return
  loading.value = true
  queried.value = true
  searchError.value = ''
  try {
    await searchRun.run(
      async (signal) => {
        // 后端 queryview/search 仅注册 POST，读取键为 key（兼容 query）。
        const r: any = await searchService.queryView(query.value, { signal })
        // R315 D1：后端返回 { data: { designList, viewList } } 分组信封，旧实现把整个对象当数组，模板 .length 为 undefined 导致有数据不渲染。
        const envelope = r?.data ?? {}
        const designList: any[] = Array.isArray(envelope.designList) ? envelope.designList : []
        const viewList: any[] = Array.isArray(envelope.viewList) ? envelope.viewList : []
        // t89：后端 t88 新增三域分组（信封只增不改）；旧后端缺键时按空数组兜底，不抛错。
        const docList: any[] = Array.isArray(envelope.docList) ? envelope.docList : []
        const processList: any[] = Array.isArray(envelope.processList) ? envelope.processList : []
        const personList: any[] = Array.isArray(envelope.personList) ? envelope.personList : []
        results.value = [
          ...designList.map((d: any) => ({ id: d.id, title: d.name, type: 'design', desc: d.category })),
          ...viewList.map((v: any) => ({ id: v.id, title: v.name, type: 'view', desc: v.category })),
          ...docList.map((d: any) => ({ id: d.id, title: d.title, type: 'doc', desc: docDesc(d) })),
          ...processList.map((p: any) => ({ id: p.id, title: p.name, type: 'process', desc: p.category })),
          ...personList.map((p: any) => ({ id: p.id, title: p.name, type: 'org', desc: orgDesc(p) })),
        ]
      },
      {
        onSettled: () => {
          loading.value = false
        },
      },
    )
  } catch (e) {
    // 旧实现无 catch：失败时列表原样不动且无任何提示，用户以为「搜到 0 条」。
    searchError.value = describeListError('搜索失败', e)
  }
}
// 结果行去向：doc 有详情页；流程定义无独立详情页，落到待办页；组织落到该人员详情页。
// design/view 暂无可跳页面，保持原样（不新增假路由）。
function openResult(r: any) {
  if (r?.type === 'doc') router.push(`/content/detail/${encodeURIComponent(String(r.id))}?source=document`)
  else if (r?.type === 'process') router.push('/workbench/todo')
  else if (r?.type === 'org') router.push('/org/person/' + encodeURIComponent(String(r.id)))
}
function countOf(type: string) {
  return results.value.filter((r) => r.type === type).length
}
// 后端单域截断到 SEARCH_PER_DOMAIN_LIMIT 时，页签要明说「已达上限」，不能让用户以为结果完整。
function atLimit(type: string): boolean {
  return countOf(type) === SEARCH_PER_DOMAIN_LIMIT
}
// t189：副标题只展示后端真实给出的可读来源；没有内容就返回空串，由模板决定不渲染。
const DOC_STATUS_LABELS: Record<string, string> = { published: '已发布', draft: '草稿' }
function docStatusLabel(status: string): string {
  return DOC_STATUS_LABELS[status.toLowerCase()] ?? status
}
function docDesc(d: any): string {
  const categoryName = String(d?.categoryName ?? '').trim()
  if (categoryName) return categoryName
  const status = String(d?.status ?? '').trim()
  return status ? docStatusLabel(status) : ''
}
function orgDesc(p: any): string {
  return String(p?.unitName ?? '').trim()
}
</script>
<style scoped>
.search-view{display:flex;flex-direction:column;gap:var(--space-4);height:100%}
.view-header{padding:var(--space-4) var(--space-5)}
.view-header h1{font-size:20px;font-weight:700;color:var(--ink);margin:0}
.subtitle{margin:var(--space-1) 0 0;color:var(--ink-secondary);font-size:var(--font-size-sm)}
.search-panel{padding:var(--space-5);flex:1}
.search-form{margin-bottom:var(--space-4)}
.search-input-lg{font-size:var(--font-size-md)}
.btn-search{white-space:nowrap}
.results{display:flex;flex-direction:column;gap:var(--space-2)}
.result-item{display:flex;align-items:center;gap:12px;padding:12px;border-radius:var(--radius-md);background:var(--surface-2);border:1px solid var(--hairline);cursor:pointer;transition:background var(--duration-fast) var(--ease-out)}
.result-item:hover{background:var(--brand-soft)}
.ri-icon{font-size:24px}
.ri-body{flex:1}
.ri-title{font-size:14px;color:var(--ink)}
.ri-desc{font-size:12px;color:var(--ink-muted);margin-top:2px}
.loading-state,.empty-state{padding:40px;text-align:center;color:var(--ink-muted)}
.loading-state .ai-skeleton-line{height:12px;border-radius:var(--radius-md);background:var(--surface-2)}
.empty-hint{margin:8px 0 0;color:var(--ink-secondary);font-size:13px}
.result-summary{display:flex;flex-wrap:wrap;gap:var(--space-2) var(--space-4);align-items:baseline;color:var(--ink-secondary);font-size:var(--font-size-sm)}
.result-limit-note{margin:0;color:var(--ink-muted);font-size:var(--font-size-xs)}
.tab-limit-hint{margin:var(--space-1) 0 0;color:var(--ink-muted);font-size:var(--font-size-xs)}
.rs-total{font-weight:600;color:var(--ink)}
.result-item:focus-visible{outline:2px solid var(--brand);outline-offset:2px}
</style>
