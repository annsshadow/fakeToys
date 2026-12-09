<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
/**
 * 只读浏览（阶段 G / F4）——移动端以「看」为主：门户页面 / 查询视图 / CMS 栏目。
 * 三个数据源分页签，各自只读列表 + 详情。
 */
import { onLoad, onShow } from '@dcloudio/uni-app'
import { ref } from 'vue'
import { cmsApi, collectApi, portalApi, queryviewApi } from '@/services'
import { readableProcessName } from '@/services/processDisplayName'
import { statusLabel } from '@/services/statusLabels'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { createLatestGate } from '@/utils/latest'
import { loadBrowseRows } from './browseFeed'

type TabKey = 'portal' | 'query' | 'cms'

const tabs: Array<{ key: TabKey; label: string }> = [
  { key: 'portal', label: '门户' },
  { key: 'query', label: '查询' },
  { key: 'cms', label: '栏目' },
]

type Row = Record<string, unknown>

const tab = ref<TabKey>('portal')
const rows = ref<Row[]>([])
const loading = ref(false)
const loadError = ref('')
const detail = ref<Row | null>(null)
const detailError = ref('')
const lastDetailRow = ref<Row | null>(null)
const detailLoading = ref(false)
const detailGate = createLatestGate()
// 页签切换/刷新的在途列表请求只认最新一次，见 utils/latest。
const listGate = createLatestGate()
// 收藏动作：busy 防重入；深链 id 等列表回来再开详情。
const collecting = ref(false)
const pendingDetailId = ref('')

function nameOf(r: Row): string {
  return String(r.name ?? r.title ?? r.flag ?? r.id ?? '未命名')
}
function descOf(r: Row): string {
  const v = r.description ?? r.alias ?? r.category ?? r.type
  return v ? String(v) : ''
}

function fetchList(): Promise<{ data?: unknown }> {
  if (tab.value === 'portal') return portalApi.pageList('default')
  // queryFlag='all' 表示不限查询（后端 list/query/{queryFlag}）
  if (tab.value === 'query') return queryviewApi.viewList('all')
  return cmsApi.columnList()
}

async function load(previousRows: Row[] = rows.value): Promise<void> {
  // 页签切得快时旧请求会晚到：只认最新一次，过期响应不写 rows/错误、不提前复位 loading。
  const token = listGate.begin()
  loading.value = true
  loadError.value = ''
  detail.value = null
  detailError.value = ''
  const result = await loadBrowseRows(() => fetchList(), previousRows)
  if (!listGate.isLatest(token)) return
  rows.value = result.rows
  if (!result.ok) loadError.value = result.error
  loading.value = false
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  await load()
  await openPendingDetail()
})

/** 深链 /pages/browse/browse?id=<id>：列表就绪后按当前页签的真实 id 找到行再开详情。 */
async function openPendingDetail(): Promise<void> {
  const id = pendingDetailId.value
  if (!id) return
  pendingDetailId.value = ''
  const row = rows.value.find((r) => String(r.id ?? r.flag ?? '') === id)
  if (!row) {
    uni.showToast({ title: '未找到该内容', icon: 'none' })
    return
  }
  await open(row)
}

onLoad((options) => {
  const id = options?.id
  if (typeof id === 'string' && id.trim()) pendingDetailId.value = id.trim()
})

/**
 * 收藏标题：取当前详情的真实标题，缺失回退列表行名称；
 * 内部键（s3-process-* / work-*）经 t34 的单一清洗口径，不把原始键当标题。
 */
function collectTitleOf(): string {
  const d = detail.value ?? {}
  const r = lastDetailRow.value ?? {}
  const candidates: unknown[] = [d.title, d.name, d.subject, d.processName, d['栏目'], r.title, r.name, r.processName, r.flag]
  for (const v of candidates) {
    if (typeof v === 'string' && v.trim()) return readableProcessName(v)
  }
  return '未命名内容'
}

/** 收藏地址：用列表行真实 id 拼 H5 详情深链，不写死、不取当前页地址。 */
function collectUrlOf(): string {
  const r = lastDetailRow.value ?? {}
  const id = String(r.id ?? r.flag ?? '')
  return id ? `/pages/browse/browse?id=${encodeURIComponent(id)}` : '/pages/browse/browse'
}

/** 收藏当前详情：成功按后端 created 区分新建/已存在，失败原样展示后端中文原因。 */
async function collectCurrent(): Promise<void> {
  if (collecting.value || !detail.value) return
  collecting.value = true
  try {
    const resp = await collectApi.create({ title: collectTitleOf(), url: collectUrlOf() })
    const created = (resp.data as { created?: boolean } | undefined)?.created
    uni.showToast({ title: created === false ? '已在收藏中' : '已收藏', icon: 'none' })
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '收藏失败，请重试', icon: 'none' })
  } finally {
    collecting.value = false
  }
}

function switchTab(key: TabKey): void {
  if (tab.value === key) return
  tab.value = key
  // 页签是用户主动换数据源：不沿用旧页签的行，失败就显示该页签自己的错误。
  void load([])
}

async function open(r: Row): Promise<void> {
  const token = detailGate.begin()
  lastDetailRow.value = r
  detailLoading.value = true
  detail.value = null
  detailError.value = ''
  try {
    const id = String(r.id ?? r.flag ?? '')
    if (!id) {
      detail.value = r
      return
    }
    let fetched: Row
    if (tab.value === 'portal') {
      fetched = ((await portalApi.pageDetail(id)) as { data?: Row }).data ?? r
    } else if (tab.value === 'query') {
      const view = String(r.view_flag ?? r.viewFlag ?? 'view')
      fetched = ((await queryviewApi.execute(view, id)) as { data?: Row }).data ?? r
    } else {
      // R56 CMS 栏目详情：只用 columnList 真实行字段，禁合成文档数/首篇（R16c）
      const desc = descOf(r)
      fetched = {
        栏目: nameOf(r),
        栏目说明: desc || '暂无描述，栏目暂无补充说明',
        栏目状态: statusLabel(r.status) || '未设置',
        创建时间: r.createTime ? String(r.createTime) : '未知',
      }
    }
    if (!detailGate.isLatest(token)) return
    detail.value = fetched
  } catch (e) {
    if (!detailGate.isLatest(token)) return
    detailError.value = e instanceof Error ? e.message : '加载失败'
  } finally {
    if (detailGate.isLatest(token)) detailLoading.value = false
  }
}

function retryDetail(): void {
  if (lastDetailRow.value) void open(lastDetailRow.value)
}

function detailText(): string {
  if (!detail.value) return ''
  try {
    return JSON.stringify(detail.value, null, 2)
  } catch {
    return String(detail.value)
  }
}
function goSearch() {
  uni.navigateTo({ url: '/pages/search/search' })
}
</script>


<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">内容</view>
      <view class="o2-title">浏览</view>
      <view class="o2-subtitle">只读内容列表 · 来源真实数据</view>
    </view>
    <view class="filter-section" role="region" aria-label="浏览筛选">
    <view class="o2-tabs">
      <view v-for="t in tabs" :key="t.key" class="o2-tab" :class="{ 'is-active': tab === t.key }" role="button" tabindex="0" :aria-label="t.label" @tap="switchTab(t.key)" @keydown.enter="switchTab(t.key)" @keydown.space.prevent="switchTab(t.key)">
        {{ t.label }}
      </view>
    </view>
    </view>

    <view class="list-section" role="region" aria-label="只读列表">
    <view v-if="loading" class="ai-skeleton-list" aria-hidden="true">
      <view v-for="i in 3" :key="i" class="ai-skeleton-line"></view>
      <view class="ai-skeleton-line short"></view>
    </view>
    <view v-else-if="rows.length === 0 && loadError" class="o2-error-banner">
      <view class="o2-error-text">{{ loadError }}</view>
      <view class="o2-retry" role="button" tabindex="0" aria-label="重新加载浏览数据" @tap="load()" @keydown.enter="load()" @keydown.space.prevent="load()">重试</view>
    </view>
    <view v-else-if="rows.length === 0" class="o2-empty-guide">
      <view class="empty-guide-emoji" aria-hidden="true">🔎</view>
      <text class="o2-empty-text">暂无数据</text>
      <text class="o2-empty-hint">暂无浏览数据，换个页签或去搜索找找看</text>
      <view class="empty-guide-actions">
        <view class="o2-cta-link" role="button" tabindex="0" aria-label="刷新浏览数据" @tap="load()" @keydown.enter="load()" @keydown.space.prevent="load()">刷新</view>
        <view class="o2-cta-link" role="button" tabindex="0" aria-label="去搜索" @tap="goSearch" @keydown.enter="goSearch" @keydown.space.prevent="goSearch">去搜索</view>
      </view>
    </view>

    <view v-else>
      <view v-if="loadError" class="o2-error-banner">
        <text class="o2-error-text">{{ loadError }}</text>
        <view class="o2-retry" role="button" tabindex="0" aria-label="重新加载浏览数据" @tap="load()" @keydown.enter="load()" @keydown.space.prevent="load()">重试</view>
      </view>
      <view v-for="(r, i) in rows" :key="String(r.id ?? i)" class="card" role="button" tabindex="0" :aria-label="'查看 ' + nameOf(r) + ' 详情'" @tap="open(r)" @keydown.enter="open(r)" @keydown.space.prevent="open(r)">
        <view class="card-title">{{ nameOf(r) }}</view>
        <view v-if="descOf(r)" class="card-desc">{{ descOf(r) }}</view>
      </view>
    </view>
    </view>

    <view class="detail-section" role="region" aria-label="详情">
    <view v-if="detailLoading" class="ai-skeleton-list" aria-hidden="true">
      <view class="ai-skeleton-line"></view>
      <view class="ai-skeleton-line short"></view>
    </view>
    <view v-else-if="detail" class="o2-detail-sheet">
      <view class="detail-head">
        <text class="detail-title">详情</text>
        <text class="detail-close" role="button" tabindex="0" aria-label="关闭详情" @tap="detail = null" @keydown.enter="detail = null" @keydown.space.prevent="detail = null">关闭</text>
      </view>
      <text class="o2-kv">{{ detailText() }}</text>
      <view class="detail-foot">
        <view class="detail-collect" :class="{ disabled: collecting }" role="button" tabindex="0" aria-label="收藏当前内容" @tap="collectCurrent" @keydown.enter="collectCurrent" @keydown.space.prevent="collectCurrent">收藏</view>
      </view>
    </view>
    <view v-if="detailError && !detailLoading" class="o2-error-banner">
      <text class="o2-error-text">{{ detailError }}</text>
      <view class="o2-cta-link" role="button" tabindex="0" aria-label="重试加载详情" @tap="retryDetail" @keydown.enter="retryDetail" @keydown.space.prevent="retryDetail">重试</view>
    </view>
    </view>
  </view>
</template>

<style scoped>
/* t32 空态引导：明确文案 + 可点击入口，不伪造数据 */
.empty-guide {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 12rpx;
  padding: 56rpx 32rpx;
  text-align: center;
  color: var(--color-text-secondary);
}
.empty-guide-emoji {
  font-size: 64rpx;
  line-height: 1.2;
}
.empty-guide-text {
  font-size: 30rpx;
  font-weight: 600;
  color: var(--color-text-primary);
}
.empty-guide-hint {
  font-size: 24rpx;
  line-height: 1.6;
  color: var(--color-text-muted);
}
.empty-guide-actions {
  display: flex;
  flex-wrap: wrap;
  justify-content: center;
  gap: 16rpx;
  margin-top: 12rpx;
}
.empty-guide-link {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  padding: 0 28rpx;
  border-radius: 999rpx;
  border: 1rpx solid var(--color-border);
  color: var(--color-text-secondary);
  font-size: 26rpx;
}
.empty-guide-link.primary {
  background: var(--color-primary-soft);
  border-color: var(--color-primary);
  color: var(--color-primary);
}

.page {
  min-height: 100vh;
  background: var(--color-bg-page);
  padding: 24rpx;
  box-sizing: border-box;
}
.tabs {
  display: flex;
  gap: 12rpx;
  margin-bottom: 24rpx;
}
.tab {
  flex: 1;
  text-align: center;
  padding: 16rpx 0;
  font-size: 28rpx;
  color: var(--color-text-body);
  background: var(--color-surface);
  border-radius: 12rpx;
}
.tab.on {
  background: var(--color-primary);
  color: var(--color-surface);
  font-weight: 600;
}
.card {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 24rpx;
  margin-bottom: 20rpx;
}
.card-title {
  font-size: 30rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.card-desc {
  margin-top: 8rpx;
  font-size: 24rpx;
  color: var(--color-text-secondary);
}
.detail {
  background: var(--color-surface);
  border-radius: 16rpx;
  padding: 24rpx;
  margin-top: 8rpx;
}
.detail-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 16rpx;
}
.detail-title {
  font-size: 28rpx;
  font-weight: 700;
  color: var(--color-text-primary);
}
.detail-close {
  font-size: 26rpx;
  color: var(--color-primary);
}
.detail-body {
  font-size: 22rpx;
  color: var(--color-text-body);
  line-height: 1.5;
  white-space: pre-wrap;
  word-break: break-all;
}
.tip {
  color: var(--color-text-secondary);
  font-size: 26rpx;
  text-align: center;
  padding: 80rpx 0;
}
.tip-error {
  color: var(--color-error);
}
.error-text {
  display: block;
  margin-bottom: 12rpx;
  line-height: 1.5;
}
.retry-btn {
  display: inline-block;
  padding: 8rpx 28rpx;
  border-radius: 24rpx;
  border: 1rpx solid var(--color-error);
  color: var(--color-error);
  font-size: 26rpx;
}
.error-banner {
  padding: 24rpx 32rpx;
  text-align: center;
  border-bottom: 1px solid var(--color-divider);
}
.detail-foot {
  display: flex;
  justify-content: flex-end;
  margin-top: 16rpx;
}
.detail-collect {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: var(--touch-target-min);
  padding: 0 32rpx;
  border-radius: 999rpx;
  border: 1rpx solid var(--color-primary);
  color: var(--color-primary);
  font-size: 28rpx;
}
.detail-collect.disabled {
  opacity: 0.6;
  pointer-events: none;
}
</style>
