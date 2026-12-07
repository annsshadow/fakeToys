<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="content-channels ai-page" data-testid="content-channels-view">
    <header class="channels-hero ai-panel glass-card">
      <h1>内容中心 · 栏目</h1>
      <p>按栏目浏览内容中心的内容组织，此处只读，不做栏目维护。</p>
    </header>

    <section class="glass-card overview-section" role="region" aria-label="栏目概览">
      <h2>栏目概览</h2>
      <p class="cc-count">{{ rows.length }}</p>
      <p class="cc-limit">数据源暂不提供更详细的栏目摘要，列表按后端真实字段展示，缺省值以破折号占位。</p>
    </section>

    <section class="glass-card list-section" role="region" aria-label="栏目列表">
      <h2>栏目列表</h2>
      <p v-if="query.isLoading.value" role="status" class="cc-state">加载中...</p>
      <div v-else-if="loadError" role="alert" class="cc-state cc-error"><span>{{ loadError }}</span><button type="button" class="btn-sm" @click="reload">重试</button></div>
      <p v-else-if="!rows.length" role="status" class="cc-state">暂无栏目</p>
      <ul v-else class="cc-rows">
        <li v-for="row in rows" :key="row.id ?? row.name" class="cc-row" data-testid="content-channel-row">
          <span class="cc-name">名称：{{ row.name ?? '—' }}</span>
          <span class="cc-parent">上级：{{ row.parentId ?? '—' }}</span>
          <span class="cc-sort">排序：{{ row.sortOrder ?? '—' }}</span>
          <span class="cc-status">状态：{{ row.status ?? '—' }}</span>
          <span class="cc-desc">描述：{{ row.description ?? '—' }}</span>
          <span class="cc-update">更新：{{ row.updateTime ?? '—' }}</span>
        </li>
      </ul>
    </section>

    <section class="glass-card back-section" role="region" aria-label="返回内容中心">
      <h2>返回内容中心</h2>
      <p>查看文档与内容请返回内容中心文档页。</p>
      <router-link to="/app/content/documents">返回内容中心 →</router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { contentCenterService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'
import { describeListError } from './listQuery'

interface ChannelRow {
  id?: string
  name?: string
  parentId?: string
  sortOrder?: number
  description?: string
  status?: string
  createTime?: string
  updateTime?: string
}

const query = useQuery({
  queryKey: ['r31', 'content', 'channels'],
  queryFn: async () => {
    const response: any = await contentCenterService.listColumns()
    const list = response?.data?.data ?? response?.data ?? []
    return (Array.isArray(list) ? list : []) as ChannelRow[]
  },
  staleTime: 30_000,
})
const rows = computed<ChannelRow[]>(() => query.data.value ?? [])
const loadError = computed(() => {
  const e = query.error.value
  return e ? describeListError('栏目列表加载失败', e) : ''
})
const qc = useQueryClient()
function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r31', 'content', 'channels'] })
}
</script>

<style scoped>
.content-channels { padding: 20px; max-width: 1180px; margin: 0 auto; }
.channels-hero { padding: 20px 24px; margin-bottom: 18px; }
.channels-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.channels-hero p { margin: 0; opacity: .8; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.cc-count { font-size: 2rem; font-weight: 700; margin: 0; }
.cc-limit { opacity: .75; font-size: .9rem; }
.cc-state { padding: 12px; opacity: .8; }
.cc-error { display: flex; gap: 12px; align-items: center; }
.cc-row { display: flex; flex-wrap: wrap; gap: 14px; padding: 8px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
</style>
