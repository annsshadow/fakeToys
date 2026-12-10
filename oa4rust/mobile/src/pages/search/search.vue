<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 搜索（阶段 G / F5）——全局检索（queryview）。
 */
import { onShow } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { searchApi } from '@/services'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { describeLoadError } from '@/utils/loadList'

type Row = Record<string, unknown>

const keyword = ref('')
const rows = ref<Row[]>([])
const loading = ref(false)
const searched = ref(false)
const searchError = ref('')
const expandedRow = ref<Row | null>(null)

onShow(async () => {
  await ensureAuthenticated()
})

async function doSearch(): Promise<void> {
  const kw = keyword.value.trim()
  if (!kw || loading.value) return
  loading.value = true
  searched.value = true
  searchError.value = ''
  try {
    const g = await searchApi.global(kw)
    // R352/t88：全局返回分组信封 {data:{designList,viewList,docList,processList,personList}}，先解包数组再 map
    const env = (g.data ?? {}) as { designList?: Row[]; viewList?: Row[]; docList?: Row[]; processList?: Row[]; personList?: Row[] }
    // _from 是前端内部来源标记（中文），不是后端枚举：设计/视图沿用「全局」，三域按来源标注。
    rows.value = [
      ...(Array.isArray(env.designList) ? env.designList : []),
      ...(Array.isArray(env.viewList) ? env.viewList : []),
    ].map((r) => ({ ...r, _from: '全局' })).concat([
      ...(Array.isArray(env.docList) ? env.docList : []).map((r) => ({ ...r, _from: '文档' })),
      ...(Array.isArray(env.processList) ? env.processList : []).map((r) => ({ ...r, _from: '流程' })),
      ...(Array.isArray(env.personList) ? env.personList : []).map((r) => ({ ...r, _from: '组织' })),
    ])
    searchError.value = ''
  } catch (error) {
    searchError.value = describeLoadError('全局检索失败', error)
  } finally {
    loading.value = false
  }
}

function titleOf(r: Row): string {
  return String(r.title ?? r.name ?? r.subject ?? r.id ?? '未命名')
}
function descOf(r: Row): string {
  const v = r.content ?? r.description ?? r.summary
  return v ? String(v).slice(0, 120) : ''
}

function openRow(r: Row) {
  expandedRow.value = expandedRow.value === r ? null : r
}

function countFrom(source: string): number {
  return rows.value.filter((r) => r._from === source).length
}

/** 三域详情只渲染后端投影字段：mobile/email 即便回归也不展示。 */
function detailEntries(r: Row): Array<[string, unknown]> {
  return Object.entries(r).filter(([key]) => !/^(?:mobile|email)$/i.test(key))
}
const FIELD_LABELS: Record<string, string> = {
  id: '标识',
  name: '名称',
  title: '标题',
  category: '分类',
  categoryName: '栏目',
  status: '状态',
  _from: '来源',
  unitName: '部门',
  query_type: '类型',
}
/** 详情区键名中文化；未登记键原样返回，不隐藏字段、不改写值。 */
function fieldLabel(key: string): string {
  return FIELD_LABELS[key] ?? key
}
</script>


<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">检索</view>
      <view class="o2-title">搜索</view>
      <view class="o2-subtitle">跨文档、流程、组织与查询设计的统一检索</view>
    </view>
    <view class="o2-searchbar" role="region" aria-label="搜索条件">
      <input
        v-model="keyword"
        class="o2-search-input"
        placeholder="搜索文档、流程、人员…"
        aria-label="搜索关键词"
        confirm-type="search"
        @confirm="doSearch"
      />
      <button class="o2-cta-btn" :disabled="loading" @tap="doSearch">搜索</button>
    </view>

    <view class="status-section" role="region" aria-label="检索状态">
    <view v-if="loading" class="ai-skeleton-list" aria-hidden="true">
      <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
      <view class="ai-skeleton-line short"></view>
    </view>
    <view v-else-if="rows.length === 0 && searchError" class="o2-error-banner">
      <view class="o2-error-text">{{ searchError }}</view>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重新检索" @tap="doSearch" @keydown.enter.prevent="doSearch" @keydown.space.prevent="doSearch">重试</view>
    </view>
    <view v-else-if="searched && rows.length === 0" class="o2-empty-guide">未找到结果</view>
    </view>

    <view v-if="searched" class="result-summary" role="status">
      共 {{ rows.length }} 条 · 设计/视图 {{ countFrom('全局') }} · 文档 {{ countFrom('文档') }} · 流程 {{ countFrom('流程') }} · 组织 {{ countFrom('组织') }}
    </view>

    <view class="result-section" role="region" aria-label="检索结果">
    <view v-if="rows.length > 0 && searchError" class="o2-error-banner">
      <text class="o2-error-text">{{ searchError }}</text>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重新检索" @tap="doSearch" @keydown.enter.prevent="doSearch" @keydown.space.prevent="doSearch">重试</view>
    </view>

    <view v-for="(r, i) in rows" :key="String(r.id ?? i)" class="card" role="button" tabindex="0" :aria-label="'查看 ' + titleOf(r) + ' 结果'" @tap="openRow(r)" @keydown.enter.prevent="openRow(r)" @keydown.space.prevent="openRow(r)">
      <view class="card-head">
        <text class="card-title">{{ titleOf(r) }}</text>
        <text class="o2-status-tag">{{ r._from }}</text>
      </view>
      <view v-if="descOf(r)" class="card-desc">{{ descOf(r) }}</view>
      <view v-if="r._from === '全局' && expandedRow === r" class="card-expand" aria-label="搜索结果字段详情">
        <view v-for="(val, key) in r" :key="key" class="o2-kv-row"><text class="expand-key">{{ fieldLabel(key) }}</text><text class="expand-val">{{ val }}</text></view>
      </view>
      <view v-if="r._from === '全局'" class="o2-cta-link">{{ expandedRow === r ? '收起详情' : '展开详情' }} ›</view>
      <view v-if="r._from !== '全局' && expandedRow === r" class="card-expand" aria-label="搜索结果字段详情">
        <view v-for="entry in detailEntries(r)" :key="entry[0]" class="o2-kv-row"><text class="expand-key">{{ fieldLabel(entry[0]) }}</text><text class="expand-val">{{ entry[1] }}</text></view>
      </view>
      <view v-if="r._from !== '全局'" class="o2-cta-link">{{ expandedRow === r ? '收起详情' : '展开详情' }} ›</view>
    </view>
    </view>
  </view>
</template>

<style scoped>
.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 24rpx;
  box-sizing: border-box;
}
.searchbar {
  display: flex;
  gap: 16rpx;
  margin-bottom: 24rpx;
}
.input {
  flex: 1;
  background: var(--color-surface);
  border-radius: 12rpx;
  padding: 18rpx 24rpx;
  font-size: 28rpx;
}
.btn {
  font-size: 28rpx;
  background: var(--color-primary);
  color: var(--color-surface);
  border-radius: 12rpx;
  padding: 0 32rpx;
}
.btn[disabled] {
  background: var(--color-placeholder);
}
.card {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 24rpx;
  margin-bottom: 20rpx;
}
.card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12rpx;
}
.card-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
  flex: 1;
}
.tag {
  font-size: 22rpx;
  color: var(--color-primary);
  background: var(--color-primary-soft);
  border-radius: 8rpx;
  padding: 4rpx 12rpx;
}
.card-desc {
  margin-top: 10rpx;
  font-size: 26rpx;
  color: var(--color-text-body);
  line-height: 1.5;
}
.result-summary {
  margin: 0 0 20rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.card-go {
  margin-top: 10rpx;
  font-size: 24rpx;
  color: var(--color-primary);
}
.tip {
  color: var(--color-text-secondary);
  font-size: 26rpx;
  text-align: center;
  padding: 80rpx 0;
}
.error-text {
  margin-bottom: 10px;
  line-height: 1.5;
}
.error-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 10px 12px;
  border-radius: 8px;
  background: var(--color-error-bg);
  color: var(--color-error);
  font-size: 13px;
}
.error-banner .error-text {
  margin-bottom: 0;
}
.retry-btn {
  flex: none;
  padding: 4px 12px;
  border-radius: 12px;
  border: 1px solid var(--color-error);
  color: var(--color-error);
  font-size: 13px;
}
</style>
