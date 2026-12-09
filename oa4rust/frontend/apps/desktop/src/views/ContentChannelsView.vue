<template>
  <div class="content-channels page-shell" data-testid="content-channels-view">
    <PageHeader title="内容中心 · 栏目" subtitle="按栏目浏览内容中心的内容组织，此处只读，不做栏目维护。" />
    <section class="o2-card overview-section" role="region" aria-label="栏目概览">
      <div class="o2-panel-head">
        <h2>栏目概览</h2>
        <span class="o2-panel-head__meta">只读视图</span>
      </div>
      <dl class="o2-kv">
        <dt>栏目总数</dt><dd>{{ rows.length }}</dd>
        <dt>数据源</dt><dd>内容中心栏目列表接口</dd>
        <dt>字段口径</dt><dd>按后端真实字段展示，缺省值以破折号占位；此处只读，不做栏目维护。</dd>
      </dl>
    </section>
    <section class="o2-card list-section" role="region" aria-label="栏目列表">
      <div class="o2-panel-head">
        <h2>栏目列表</h2>
        <span class="o2-panel-head__meta">共 {{ rows.length }} 条</span>
      </div>
      <p v-if="query.isLoading.value" role="status" class="cc-state">加载中...</p>
      <div v-else-if="loadError" role="alert" class="cc-state cc-error"><span>{{ loadError }}</span><button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reload">重试</button></div>
      <p v-else-if="!rows.length" role="status" class="cc-state">暂无栏目</p>
      <div v-else class="o2-table-wrap">
        <table class="o2-table cc-table">
          <thead><tr><th>名称</th><th>上级</th><th class="o2-cell-num">排序</th><th>状态</th><th>描述</th><th>更新</th></tr></thead>
          <tbody>
            <tr v-for="row in rows" :key="row.id ?? row.name" data-testid="content-channel-row">
              <td class="o2-cell-strong">{{ row.name ?? '—' }}</td>
              <td>{{ row.parentId ?? '—' }}</td><td class="o2-cell-num">{{ row.sortOrder ?? '—' }}</td>
              <td><StatusTag :status="String(row.status ?? '')" :label-map="STATUS_LABELS" :tone-map="STATUS_TONES" /></td>
              <td>{{ row.description ?? '—' }}</td><td>{{ row.updateTime ?? '—' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
    <section class="o2-card back-section" role="region" aria-label="返回内容中心">
      <h2 class="cc-back-title">返回内容中心</h2>
      <router-link class="o2-btn o2-btn--ghost o2-btn--sm" to="/content/documents">前往内容中心 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
    </section>
  </div>
</template>
<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'
import { PageHeader, StatusTag } from '@oa4rust/ui'
import { describeListError } from './listQuery'
interface ChannelRow { id?: string; name?: string; parentId?: string; sortOrder?: number; description?: string; status?: string; createTime?: string; updateTime?: string }
const STATUS_LABELS: Record<string, string> = { active: '启用', inactive: '停用', draft: '草稿', published: '已发布', disabled: '已停用', '': '未知' }
const STATUS_TONES: Record<string, string> = { active: 'success', inactive: 'neutral', draft: 'neutral', published: 'success', disabled: 'danger' }
const query = useQuery({ queryKey: ['r31', 'content', 'channels'], queryFn: async () => { const response: any = await contentCenterService.listColumns(); const list = response?.data?.data ?? response?.data ?? []; return (Array.isArray(list) ? list : []) as ChannelRow[] }, staleTime: 30_000 })
const rows = computed<ChannelRow[]>(() => query.data.value ?? [])
const loadError = computed(() => { const e = query.error.value; return e ? describeListError('栏目列表加载失败', e) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r31', 'content', 'channels'] }) }
</script>
<style scoped>
/* 宽度与内边距交给全局 .page-shell（与 ContentDocumentsView 同一策略），这里只管本页节奏。 */
.overview-section, .list-section { padding: var(--space-5); margin-bottom: var(--space-4); }
.back-section { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--space-3); padding: var(--space-3) var(--space-5); }
.cc-back-title { margin: 0; font-size: var(--font-size-sm); font-weight: var(--font-weight-semibold); color: var(--ink-secondary); }
.cc-state { margin: 0; padding: var(--space-3); color: var(--ink-secondary); }
.cc-error { display: flex; flex-wrap: wrap; gap: var(--space-3); align-items: center; color: var(--color-error); }
</style>
