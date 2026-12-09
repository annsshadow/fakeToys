// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t27 渲染级断言：待办行不得直出英文枚举原值（active/pending 等），标题不得带 start: 活动令牌。
 * 用 SSR（vue/server-renderer）挂载真实视图，并预置 vue-query 缓存让行同步渲染；
 * 断言的是渲染后的文本，不是源码字符串。
 */
import { describe, expect, it } from 'vitest'
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { createMemoryHistory, createRouter } from 'vue-router'
import WorkbenchTodo from './WorkbenchTodo.vue'

const ROW = { id: 't27-1', title: 'start:季度报销单审批', status: 'active', taskStatus: 'pending', createTime: '2026-12-10 09:30', source: 'approve' }

async function renderTodo(rows: unknown[]): Promise<string> {
  const queryClient = new QueryClient({ defaultOptions: { queries: { staleTime: 60_000, retry: false } } })
  queryClient.setQueryData(['r14', 'workbench', 'todo', 1, 20], { rows, total: rows.length })
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/workbench/todo', component: { render: () => null } },
      { path: '/approval/todo', component: { render: () => null } },
      { path: '/approval/detail/:id', component: { render: () => null } },
    ],
  })
  await router.push('/workbench/todo')
  await router.isReady()
  const app = createSSRApp({ render: () => h(WorkbenchTodo) })
  app.use(VueQueryPlugin, { queryClient })
  app.use(router)
  return renderToString(app)
}

const textOf = (html: string): string => html.replace(/<[^>]*>/g, ' ')

describe('t27 我的待办：枚举中文化与活动令牌清洗（渲染级）', () => {
  it('行内状态与任务状态渲染为中文标签，不直出 active/pending', async () => {
    const html = await renderTodo([ROW])
    expect(html).toContain('生效中')
    expect(html).toContain('待处理')
    const text = textOf(html)
    expect(text).not.toMatch(/\bactive\b/i)
    expect(text).not.toMatch(/\bpending\b/i)
  })

  it('标题剥掉 start: 活动令牌（后端拼入），非活动令牌标题原样保留', async () => {
    const html = await renderTodo([ROW, { ...ROW, id: 't27-2', title: 'work-reject-1795165797579-yio31s' }])
    expect(html).toContain('季度报销单审批')
    expect(html).not.toContain('start:季度报销单审批')
    expect(html).toContain('work-reject-1795165797579-yio31s')
  })
})
