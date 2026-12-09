<template>
  <div class="approval-cc page-shell" data-testid="approval-cc-view">
    <header class="cc-hero o2-card">
      <h1>抄送我的</h1>
      <p>这里只列出抄送给我的待阅记录，审批办理请到待我审批。</p>
    </header>
    <section class="o2-card overview-section" role="region" aria-label="待阅概览">
      <h2>待阅概览</h2>
      <p class="cc-count">{{ rows.length }}</p>
      <p class="cc-limit">标题、应用与流程按记录真字段显示；缺失时以破折号占位；已读状态按记录 xread 显示；仅列出抄送给我的待阅记录。</p>
    </section>
    <section class="o2-card list-section" role="region" aria-label="待阅列表">
      <h2>待阅列表</h2>
      <p v-if="query.isLoading.value" role="status" class="cc-state">加载中...</p>
      <div v-else-if="loadError" role="alert" class="cc-state cc-error"><span>{{ loadError }}</span><button type="button" class="o2-btn o2-btn--ghost" @click="reload">重试</button></div>
      <p v-else-if="!rows.length" role="status" class="cc-state">暂无待阅记录</p>
      <ul v-else class="cc-rows">
        <li v-for="row in rows" :key="row.id" class="cc-row" data-testid="approval-cc-row">
          <div class="cc-row-head">
            <span class="cc-title">标题：{{ row.title ?? '—' }}</span>
            <StatusTag :status="row.xread ? '已读' : '未读'" :labelMap="{ '已读': '已读', '未读': '未读' }" :toneMap="{ '已读': 'neutral', '未读': 'warning' }" />
          </div>
          <div class="cc-row-meta">
            <span class="cc-app">应用：{{ row.applicationName ?? '—' }}</span>
            <span class="cc-process">流程：{{ row.processName ?? '—' }}</span>
            <span class="cc-id">记录号：{{ row.id }}</span>
            <span class="cc-time">记录时间：{{ row.createTime ?? row.updateTime ?? '—' }}</span>
          </div>
          <router-link class="o2-cta-link cc-row-action" :to="'/approval/detail/' + encodeURIComponent(String(row.id ?? ''))">查看详情 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
        </li>
      </ul>
    </section>
    <Pagination :page="page" :page-size="pageSize" :total="rows.length" @update:page="onPageChange" @update:page-size="onPageSizeChange" />
    <section class="o2-card back-section" role="region" aria-label="返回审批">
      <h2>返回审批</h2>
      <p>需要处理审批任务时，前往待我审批。</p>
      <router-link class="o2-cta-link" to="/approval/todo">前往待我审批 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
    </section>
  </div>
</template>
<script setup lang="ts">
import { approvalTaskService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed, ref } from 'vue'
import { Pagination, StatusTag } from '@oa4rust/ui'
import { describeListError } from './listQuery'
import { requireSuccess } from './envelopeGuard'
interface CcRow { id?: string; title?: string; applicationName?: string; processName?: string; createTime?: string; updateTime?: string; xread?: boolean }
const page = ref(1)
const pageSize = ref(20)
const query = useQuery({
  queryKey: ['r29', 'approval', 'cc', page.value, pageSize.value],
  queryFn: async () => {
    const response: any = requireSuccess(await approvalTaskService.listMyReads(page.value, pageSize.value))
    const list = response?.data?.data ?? response?.data ?? []
    return (Array.isArray(list) ? list : []) as CcRow[]
  },
  staleTime: 30_000,
})
const rows = computed<CcRow[]>(() => query.data.value ?? [])
const loadError = computed(() => { const e = query.error.value; return e ? describeListError('待阅记录加载失败', e) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r29', 'approval', 'cc'] }) }
function onPageChange(next: number): void { page.value = next }
function onPageSizeChange(size: number): void { pageSize.value = size; page.value = 1 }
</script>
<style scoped>
/* 卡片 / 标题 / 胶囊 / CTA 一律消费 o2-design.css 与共享组件，本页只保留行布局。 */
.approval-cc { max-width: 1180px; margin: 0 auto; }
.cc-hero { margin-bottom: var(--space-3); }
.cc-hero h1 { margin: 0 0 6px; color: var(--ink); font-size: var(--font-size-lg); font-weight: var(--font-weight-semibold); }
.cc-hero p { margin: 0; color: var(--ink-muted); font-size: var(--font-size-sm); }
.overview-section, .list-section, .back-section { margin-bottom: var(--space-3); }
.cc-count { margin: 0; color: var(--ink); font-size: var(--font-size-2xl); font-weight: var(--font-weight-semibold); font-variant-numeric: tabular-nums; }
.cc-limit { margin: var(--space-1) 0 0; color: var(--ink-muted); font-size: var(--font-size-xs); }
.cc-state { padding: var(--space-3); color: var(--ink-muted); font-size: var(--font-size-sm); }
.cc-error { display: flex; align-items: center; gap: var(--space-2); color: var(--color-error); }
.cc-rows { display: flex; flex-direction: column; gap: var(--space-2); margin: 0; padding: 0; list-style: none; }
.cc-row { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: var(--space-1) var(--space-3); padding: var(--space-3) var(--space-4); border: 1px solid var(--hairline); border-radius: var(--radius-md); background: var(--surface); transition: border-color var(--duration-fast) var(--ease-out), box-shadow var(--duration-fast) var(--ease-out); }
.cc-row:hover { border-color: var(--brand); box-shadow: var(--shadow-elev-1); }
.cc-row-head { display: flex; grid-column: 1; align-items: center; gap: var(--space-2); min-width: 0; }
.cc-title { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink); font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); }
.cc-row-meta { display: flex; grid-column: 1; flex-wrap: wrap; gap: var(--space-1) var(--space-3); color: var(--ink-muted); font-size: var(--font-size-xs); }
.cc-row-action { grid-column: 2; grid-row: 1 / span 2; align-self: center; }
@media (max-width: 720px) { .cc-row { grid-template-columns: minmax(0, 1fr); } .cc-row-action { grid-column: 1; grid-row: auto; justify-self: start; } }
</style>
