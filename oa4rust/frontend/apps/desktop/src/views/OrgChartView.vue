<!-- Copyright (C) 2026 annsshadow -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<template>
  <div class="org-chart ai-page" data-testid="org-chart-view">
    <header class="chart-hero ai-panel glass-card">
      <h1>组织架构</h1>
      <p>按部门层级浏览组织架构，此处只读，不提供人员清单或人员查询。</p>
    </header>

    <section class="glass-card overview-section" role="region" aria-label="架构概览">
      <h2>架构概览</h2>
      <p class="oc-count">部门总数：{{ flatRows.length }}</p>
      <p class="oc-limit">数据源暂不提供更详细的架构摘要，树按后端真实字段展示，缺省值以破折号占位。</p>
    </section>

    <section class="glass-card tree-section" role="region" aria-label="部门层级树">
      <h2>部门层级树</h2>
      <p v-if="query.isLoading.value" role="status" class="oc-state">加载中...</p>
      <div v-else-if="loadError" role="alert" class="oc-state oc-error"><span>{{ loadError }}</span><button type="button" class="btn-sm" @click="reload">重试</button></div>
      <p v-else-if="!flatRows.length" role="status" class="oc-state">暂无部门</p>
      <ul v-else class="oc-rows">
        <li v-for="dept in flatRows" :key="String(dept.id ?? dept.name)" class="org-node oc-row" :style="{ paddingLeft: dept.depth * 18 + 'px' }">
          <span class="oc-name">{{ dept.name ?? dept.id ?? '—' }}</span>
          <span class="oc-meta">ID：{{ dept.id ?? '—' }} ｜ 上级：{{ dept.parentId ?? '—' }} ｜ 层级：{{ dept.level ?? '—' }}</span>
        </li>
      </ul>
    </section>

    <section class="glass-card back-section" role="region" aria-label="返回通讯录">
      <h2>返回通讯录</h2>
      <p>人员清单与查询请返回组织通讯录。</p>
      <router-link to="/app/org/directory">返回通讯录 →</router-link>
    </section>
  </div>
</template>

<script setup lang="ts">
import { orgPersonService } from '../../../../packages/apis/src/domainFacades'
import { useQuery, useQueryClient } from '@tanstack/vue-query'
import { computed } from 'vue'
import { describeListError } from './listQuery'

interface DeptNode {
  id?: string
  name?: string
  parentId?: string
  level?: number
  children?: DeptNode[]
}
interface FlatDeptNode extends DeptNode { depth: number }

/** 后端 departments_tree 按 parent_id 组装任意深度 children；递归展开为带 depth 的行，不丢深层节点。 */
function flattenNodes(nodes: DeptNode[], depth = 0): FlatDeptNode[] {
  const out: FlatDeptNode[] = []
  for (const node of nodes) {
    out.push({ ...node, depth })
    out.push(...flattenNodes(node.children ?? [], depth + 1))
  }
  return out
}

const query = useQuery({
  queryKey: ['r33', 'org', 'chart'],
  queryFn: async () => {
    const response: any = await orgPersonService.getDepartmentTree()
    const list = response?.data?.data ?? response?.data ?? []
    return (Array.isArray(list) ? list : []) as DeptNode[]
  },
  staleTime: 30_000,
})
const rows = computed<DeptNode[]>(() => query.data.value ?? [])
const flatRows = computed<FlatDeptNode[]>(() => flattenNodes(rows.value))
const loadError = computed(() => {
  const e = query.error.value
  return e ? describeListError('部门层级树加载失败', e) : ''
})
const qc = useQueryClient()
function reload(): void {
  void qc.invalidateQueries({ queryKey: ['r33', 'org', 'chart'] })
}
</script>

<style scoped>
.org-chart { padding: 20px; max-width: 1180px; margin: 0 auto; }
.chart-hero { padding: 20px 24px; margin-bottom: 18px; }
.chart-hero h1 { font-size: 1.6rem; margin: 0 0 6px; }
.chart-hero p { margin: 0; opacity: .8; }
.glass-card { padding: 16px; margin-bottom: 18px; border-radius: 10px; }
.glass-card h2 { font-size: 1.05rem; margin: 0 0 10px; }
.oc-count { font-size: 1.4rem; font-weight: 700; margin: 0; }
.oc-limit { opacity: .75; font-size: .9rem; }
.oc-state { padding: 12px; opacity: .8; }
.oc-error { display: flex; gap: 12px; align-items: center; }
.oc-rows { list-style: none; padding-left: 0; margin: 0; }
.oc-row { padding: 6px 0; border-bottom: 1px solid rgba(127,127,127,.2); }
.oc-meta { opacity: .75; font-size: .9rem; margin-left: 8px; }
</style>
