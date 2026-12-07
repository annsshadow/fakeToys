<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 搜索（阶段 G / F5）——全局检索（queryview）+ 论坛主题。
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
  const failed: string[] = []
  try {
    const out: Row[] = []
    // 两个来源各自容错：任一失败不影响另一来源结果，但失败必须可见。
    try {
      const g = await searchApi.global(kw)
      // R352：全局返回分组信封 {data:{designList,viewList}}，先解包数组再 map
      const env = (g.data ?? {}) as { designList?: Row[]; viewList?: Row[] }
      const rowsG: Row[] = [
        ...(Array.isArray(env.designList) ? env.designList : []),
        ...(Array.isArray(env.viewList) ? env.viewList : []),
      ]
      out.push(...rowsG.map((r) => ({ ...r, _from: '全局' })))
    } catch (error) {
      failed.push(describeLoadError('全局检索失败', error))
    }
    try {
      const b = await searchApi.bbsSubject(kw)
      // R352：论坛返回 {data:{data:[...],total}}，解包内层数组，兼容单层数组
      const rowsB: Row[] = Array.isArray(b.data)
        ? b.data
        : Array.isArray((b.data as { data?: Row[] })?.data)
          ? (b.data as { data: Row[] }).data
          : []
      out.push(...rowsB.map((r) => ({ ...r, _from: '论坛' })))
    } catch (error) {
      failed.push(describeLoadError('论坛检索失败', error))
    }
    // 两个来源都失败时保留上一次结果；只要有来源成功，就以本次结果为准。
    if (!failed.length || out.length > 0) rows.value = out
    searchError.value = failed.join('；')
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

// 论坛主题结果可深链主题详情（其余来源暂无移动详情页）。
function openRow(r: Row) {
  const id = typeof r.id === 'string' ? r.id : ''
  if (r._from === '论坛' && id) {
    uni.navigateTo({ url: `/pages/bbs/topic?id=${encodeURIComponent(id)}` })
    expandedRow.value = null
    return
  }
  expandedRow.value = expandedRow.value === r ? null : r
}
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="searchbar" role="region" aria-label="搜索条件">
      <input
        v-model="keyword"
        class="input"
        placeholder="搜索主题、设计、视图…"
        aria-label="搜索关键词"
        confirm-type="search"
        @confirm="doSearch"
      />
      <button class="btn ai-brand-fill" :disabled="loading" @tap="doSearch">搜索</button>
    </view>

    <view class="status-section" role="region" aria-label="检索状态">
    <view v-if="loading" class="ai-skeleton-list" aria-hidden="true">
      <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
      <view class="ai-skeleton-line short"></view>
    </view>
    <view v-else-if="rows.length === 0 && searchError" class="tip tip-error">
      <view class="error-text">{{ searchError }}</view>
      <view class="retry-btn" role="button" tabindex="0" aria-label="重新检索" @tap="doSearch" @keydown.enter.prevent="doSearch" @keydown.space.prevent="doSearch">重试</view>
    </view>
    <view v-else-if="searched && rows.length === 0" class="tip">未找到结果</view>
    </view>

    <view class="result-section" role="region" aria-label="检索结果">
    <view v-if="rows.length > 0 && searchError" class="error-banner">
      <text class="error-text">{{ searchError }}</text>
      <view class="retry-btn" role="button" tabindex="0" aria-label="重新检索" @tap="doSearch" @keydown.enter.prevent="doSearch" @keydown.space.prevent="doSearch">重试</view>
    </view>

    <view v-for="(r, i) in rows" :key="String(r.id ?? i)" class="card" role="button" tabindex="0" :aria-label="'查看 ' + titleOf(r) + ' 结果'" @tap="openRow(r)" @keydown.enter.prevent="openRow(r)" @keydown.space.prevent="openRow(r)">
      <view class="card-head">
        <text class="card-title">{{ titleOf(r) }}</text>
        <text class="tag">{{ r._from }}</text>
      </view>
      <view v-if="descOf(r)" class="card-desc">{{ descOf(r) }}</view>
      <view v-if="r._from === '论坛' && r.id" class="card-go">查看主题 ›</view>
      <view v-if="r._from === '全局' && expandedRow === r" class="card-expand" aria-label="搜索结果字段详情">
        <view v-for="(val, key) in r" :key="key" class="expand-row"><text class="expand-key">{{ key }}</text><text class="expand-val">{{ val }}</text></view>
      </view>
      <view v-if="r._from === '全局'" class="card-go">{{ expandedRow === r ? '收起详情' : '展开详情' }} ›</view>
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
