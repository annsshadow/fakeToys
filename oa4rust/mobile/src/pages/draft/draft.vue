<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->

<script setup lang="ts">
import { onShow } from '@dcloudio/uni-app'
import { computed, ref } from 'vue'
import { type DraftRow, draftApi } from '@/services'
import { readableProcessName } from '@/services/processDisplayName'
import { ensureAuthenticated } from '@/utils/auth-guard'
import { formatDateTime } from '@/utils/datetime'
import { describeLoadError } from '@/utils/loadList'

/** 后端 page_window：page 从 1 开始；列表接口的 count 是总数，不是页长。 */
const PAGE_SIZE = 20

const rows = ref<DraftRow[]>([])
const total = ref(0)
const page = ref(1)
const loading = ref(false)
const loaded = ref(false)
const loadError = ref('')
const removingId = ref('')
const deleteWarning = ref('')

const pageCount = computed(() => Math.max(1, Math.ceil(total.value / PAGE_SIZE)))
const pageSummary = computed(() => `共 ${total.value} 条 · 第 ${page.value} / ${pageCount.value} 页`)
const hasPrev = computed(() => page.value > 1)
const hasNext = computed(() => page.value < pageCount.value)

// onShow 与重试共用 load：序号只让最新一次回写，避免删除后的旧响应覆盖新数据。
let loadSeq = 0

function idOf(row: DraftRow): string {
  return typeof row.id === 'string' ? row.id : ''
}

/** 标题走 t34 的单一清洗口径；内部键被剥空时给「未命名草稿」。 */
function titleOf(row: DraftRow): string {
  const raw = typeof row.title === 'string' ? row.title : ''
  const cleaned = readableProcessName(raw)
  return cleaned === '未命名流程' ? '未命名草稿' : cleaned
}

function processNameOf(row: DraftRow): string {
  const cleaned = readableProcessName(typeof row.processName === 'string' ? row.processName : '')
  return cleaned === '未命名流程' ? '—' : cleaned
}

/** 列表只投影 id/createTime/updateTime：缺失显示「—」，不把字段名当值；有值统一到分钟精度（复用 t128 的 formatDateTime）。 */
function timeOf(row: DraftRow): string {
  const raw = row.updateTime || row.createTime
  const text = typeof raw === 'string' ? raw.trim() : ''
  return text ? formatDateTime(text) : '—'
}

async function load() {
  const seq = ++loadSeq
  loading.value = true
  loadError.value = ''
  try {
    const res = await draftApi.listMine(page.value, PAGE_SIZE)
    if (seq !== loadSeq) return
    rows.value = Array.isArray(res.data) ? res.data : []
    total.value = typeof res.count === 'number' && Number.isFinite(res.count) ? res.count : rows.value.length
    // 删掉末页最后一条后当前页会越界：回退一页重拉，不展示空页。
    if (rows.value.length === 0 && page.value > 1) {
      page.value -= 1
      loading.value = false
      await load()
      return
    }
  } catch (e) {
    if (seq !== loadSeq) return
    loadError.value = describeLoadError('加载草稿失败', e)
  } finally {
    if (seq === loadSeq) {
      loading.value = false
      loaded.value = true
    }
  }
}

function goPage(delta: number) {
  if (loading.value) return
  const next = page.value + delta
  if (next < 1 || next > pageCount.value) return
  page.value = next
  void load()
}

/** 「继续编辑」把草稿 id 带回发起页；缺标识时留在列表页提示，不跳空页。 */
function continueEdit(row: DraftRow): void {
  const id = idOf(row)
  if (!id) {
    uni.showToast({ title: '该草稿缺少标识，无法继续编辑', icon: 'none' })
    return
  }
  uni.navigateTo({ url: '/pages/process/start?draft=' + encodeURIComponent(id) })
}

async function removeRow(row: DraftRow) {
  if (removingId.value) return
  const id = idOf(row)
  if (!id) {
    uni.showToast({ title: '该草稿缺少标识，无法删除', icon: 'none' })
    return
  }
  const title = titleOf(row)
  removingId.value = id
  deleteWarning.value = ''
  try {
    // 删除不可恢复：先二次确认，确认期间 removingId 防止连点开多个弹窗。
    const confirmed = await new Promise<boolean>((resolve) => {
      uni.showModal({
        title: '删除草稿',
        content: `确认删除草稿「${title}」？删除后不可恢复，已填写的表单内容会一并丢失。`,
        success: (m) => resolve(Boolean(m.confirm)),
        fail: () => resolve(false),
      })
    })
    if (!confirmed) return
    await draftApi.remove(id)
    await load()
    if (rows.value.some((r) => idOf(r) === id)) {
      // 后端 DELETE /draft/{id} 目前只返回详情、不删行：如实提示，不宣称成功。
      deleteWarning.value = `草稿「${title}」仍在列表中，服务器未确认删除，请稍后重试。`
    } else {
      uni.showToast({ title: '已删除', icon: 'none' })
    }
  } catch (e) {
    uni.showToast({ title: e instanceof Error ? e.message : '删除失败，请重试', icon: 'none' })
  } finally {
    removingId.value = ''
  }
}

onShow(async () => {
  if (!(await ensureAuthenticated())) return
  void load()
})
</script>

<template>
  <view class="page ai-surface-gradient">
    <view class="o2-page-head">
      <view class="o2-eyebrow">内容</view>
      <view class="o2-title">草稿箱</view>
      <view class="o2-subtitle">已保存的流程草稿，可继续编辑或删除</view>
    </view>

    <view v-if="loadError" class="o2-error-banner" role="alert">
      <text class="o2-error-text">{{ loadError }}</text>
      <view
        class="o2-retry"
        role="button"
        tabindex="0"
        aria-label="重试加载草稿"
        @tap="load"
        @keydown.enter.prevent="load"
        @keydown.space.prevent="load"
      >重试</view>
    </view>

    <view v-if="deleteWarning" class="o2-error-banner" role="alert">
      <text class="o2-error-text">{{ deleteWarning }}</text>
    </view>

    <view v-if="loading && !loaded" class="ai-skeleton-list" aria-hidden="true">
      <view v-for="n in 3" :key="n" class="ai-skeleton-line"></view>
      <view class="ai-skeleton-line short"></view>
    </view>

    <view v-else-if="loaded && !rows.length && !loadError" class="o2-empty-guide" role="region" aria-label="草稿空态">
      <text class="o2-empty-text">暂无保存的草稿</text>
      <text class="o2-empty-hint">在流程发起页填写并保存后，草稿会出现在这里</text>
    </view>

    <view v-else-if="rows.length" class="draft-list" role="region" aria-label="草稿列表">
      <view v-for="(row, i) in rows" :key="idOf(row) || i" class="o2-list-row draft-row">
        <view class="o2-row-main">
          <text class="o2-row-title">{{ titleOf(row) }}</text>
          <text class="o2-status-tag">草稿</text>
        </view>
        <text class="o2-row-meta">流程：{{ processNameOf(row) }}</text>
        <text class="o2-row-meta">更新时间：{{ timeOf(row) }}</text>
        <view class="o2-row-actions">
          <view
            class="o2-cta-btn"
            role="button"
            tabindex="0"
            :aria-label="'继续编辑草稿 ' + titleOf(row)"
            @tap="continueEdit(row)"
            @keydown.enter.prevent="continueEdit(row)"
            @keydown.space.prevent="continueEdit(row)"
          >继续编辑</view>
          <view
            class="o2-cta-btn is-danger"
            role="button"
            tabindex="0"
            :aria-label="'删除草稿 ' + titleOf(row)"
            :aria-disabled="removingId === idOf(row)"
            @tap="removeRow(row)"
            @keydown.enter.prevent="removeRow(row)"
            @keydown.space.prevent="removeRow(row)"
          >{{ removingId === idOf(row) ? '删除中…' : '删除' }}</view>
        </view>
      </view>
    </view>

    <view v-if="loaded && !loadError" class="draft-pager" role="navigation" aria-label="草稿分页">
      <text class="draft-pager-summary">{{ pageSummary }}</text>
      <view class="draft-pager-actions">
        <button class="o2-cta-btn is-muted" :disabled="!hasPrev || loading" @tap="goPage(-1)">上一页</button>
        <button class="o2-cta-btn is-muted" :disabled="!hasNext || loading" @tap="goPage(1)">下一页</button>
      </view>
    </view>
  </view>
</template>

<style scoped>
.page {
  min-height: 100vh;
  padding: var(--space-4);
  background: var(--color-bg-page);
  box-sizing: border-box;
}
.draft-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}
.draft-pager {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  margin-top: var(--space-4);
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-lg);
  background: var(--surface);
  border: 1rpx solid var(--hairline);
}
.draft-pager-summary {
  font-size: var(--font-size-sm);
  color: var(--ink-secondary);
}
.draft-pager-actions {
  display: flex;
  gap: var(--space-3);
}
.draft-pager-actions button {
  flex: 1;
}
</style>
