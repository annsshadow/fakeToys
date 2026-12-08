<template>
  <div class="content-channels page-shell" data-testid="content-channels-view">
    <PageHeader title="内容中心 · 栏目" subtitle="按栏目浏览内容中心的内容组织，此处只读，不做栏目维护。" />
    <section class="o2-card overview-section" role="region" aria-label="栏目概览">
      <h2>栏目概览</h2>
      <p class="cc-count">{{ rows.length }}</p>
      <p class="cc-limit">数据源暂不提供更详细的栏目摘要，列表按后端真实字段展示，缺省值以破折号占位。</p>
    </section>
    <section class="o2-card list-section" role="region" aria-label="栏目列表">
      <h2>栏目列表</h2>
      <p v-if="query.isLoading.value" role="status" class="cc-state">加载中...</p>
      <div v-else-if="loadError" role="alert" class="cc-state cc-error"><span>{{ loadError }}</span><button type="button" class="o2-btn o2-btn--ghost o2-btn--sm" @click="reload">重试</button></div>
      <p v-else-if="!rows.length" role="status" class="cc-state">暂无栏目</p>
      <div v-else class="o2-table-wrap">
        <table class="o2-table cc-table">
          <thead><tr><th>名称</th><th>上级</th><th>排序</th><th>状态</th><th>描述</th><th>更新</th></tr></thead>
          <tbody>
            <tr v-for="row in rows" :key="row.id ?? row.name" data-testid="content-channel-row">
              <td class="o2-cell-strong">{{ row.name ?? '—' }}</td>
              <td>{{ row.parentId ?? '—' }}</td><td>{{ row.sortOrder ?? '—' }}</td>
              <td><StatusTag :status="String(row.status ?? '')" /></td>
              <td>{{ row.description ?? '—' }}</td><td>{{ row.updateTime ?? '—' }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>
    <section class="o2-card back-section" role="region" aria-label="返回内容中心">
      <h2>返回内容中心</h2>
      <router-link class="o2-btn o2-btn--primary o2-btn--sm" to="/content/documents">返回内容中心 <span class="o2-cta-arrow" aria-hidden="true">→</span></router-link>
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
const query = useQuery({ queryKey: ['r31', 'content', 'channels'], queryFn: async () => { const response: any = await contentCenterService.listColumns(); const list = response?.data?.data ?? response?.data ?? []; return (Array.isArray(list) ? list : []) as ChannelRow[] }, staleTime: 30_000 })
const rows = computed<ChannelRow[]>(() => query.data.value ?? [])
const loadError = computed(() => { const e = query.error.value; return e ? describeListError('栏目列表加载失败', e) : '' })
const qc = useQueryClient()
function reload(): void { void qc.invalidateQueries({ queryKey: ['r31', 'content', 'channels'] }) }
</script>
<style scoped>
.content-channels { padding: 20px; max-width: 1180px; margin: 0 auto; }
.o2-card { padding: 16px; margin-bottom: 18px; }
.o2-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.cc-count { font-size: 2rem; font-weight: 700; margin: 0; }
.cc-limit { opacity: .75; font-size: .9rem; }
.cc-state { padding: 12px; opacity: .8; }
.cc-error { display: flex; gap: 12px; align-items: center; }
</style>
