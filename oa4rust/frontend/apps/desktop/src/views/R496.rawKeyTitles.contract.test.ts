// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t45 渲染级断言：已办/抄送页的标题字段不得直出后端内部键
 * （work-reject-… / start: / s3-process-… / 16 位以上 hex），标题必须复用 utils/processTitle 清洗。
 * 用 SSR（vue/server-renderer）挂载真实视图，并预置 vue-query 缓存让行同步渲染；
 * 断言的是渲染后的主标题文本，不是源码字符串。反证用例把清洗函数换成恒等函数，
 * 证明②的断言在未清洗时确实会红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { createSSRApp, h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import { QueryClient, VueQueryPlugin } from '@tanstack/vue-query'
import { createMemoryHistory, createRouter } from 'vue-router'

const VDIR = import.meta.dirname
/** 三类真实输入：后端内部键、业务名拼实例键、纯 UUID。 */
const RAW_INPUTS = [
  'work-reject-1795166721929-yttq3r',
  'S3 运行闭环 work-1795166639123-yltovm',
  '3f2a9c1e-8b7d-4a2e-9f10-2c3d4e5f6a7b',
]
/** 原始键特征：后端内部前缀或 16 位以上 hex 片段。 */
const RAW_KEY = /work-|start:|s3-process-|[0-9a-f]{16,}/i

type Kind = 'done' | 'cc'

async function renderView(kind: Kind, rows: unknown[]): Promise<string> {
  const { default: View } = kind === 'done' ? await import('./ApprovalDoneView.vue') : await import('./ApprovalCcView.vue')
  const queryClient = new QueryClient({ defaultOptions: { queries: { staleTime: 60_000, retry: false } } })
  // ApprovalDoneView.vue:106 的 queryKey 含 page/pageSize（默认 1/20），且 queryFn 返回
  // { rows, total }（:107-114）→ 预置的 key 与数据形状都必须同形。
  queryClient.setQueryData(
    kind === 'done' ? ['r16', 'approval', 'done', 1, 20] : ['r29', 'approval', 'cc', 1, 20],
    { rows, total: (rows as unknown[]).length },
  )
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: { render: () => null } }],
  })
  await router.push(kind === 'done' ? '/approval/done' : '/approval/cc')
  await router.isReady()
  const app = createSSRApp({ render: () => h(View) })
  app.use(VueQueryPlugin, { queryClient })
  app.use(router)
  return renderToString(app)
}

/** 取渲染后每行主标题的文本（已办 .done-title / 抄送 .cc-title）。 */
function titles(html: string, kind: Kind): string[] {
  const re = kind === 'done' ? /<div class="o2-row-title done-title"[^>]*>([\s\S]*?)<\/div>/g : /<span class="cc-title"[^>]*>([\s\S]*?)<\/span>/g
  return [...html.matchAll(re)].map((match) => match[1].replace(/<[^>]*>/g, '').trim())
}

const rowsOf = (): Record<string, unknown>[] =>
  RAW_INPUTS.map((title, index) => ({ id: 'row-' + index, title, processName: '', createTime: '2026-12-10 09:00', xread: false, taskStatus: 'completed' }))

describe('t45 已办/抄送标题：机器键不进主标题（渲染级）', () => {
  it('①两个视图都从 ../utils/processTitle 导入清洗工具', () => {
    for (const file of ['ApprovalDoneView.vue', 'ApprovalCcView.vue']) {
      const source = readFileSync(resolve(VDIR, file), 'utf8')
      expect(source, file + ' 未复用 processTitle').toContain("from '../utils/processTitle'")
      expect(source, file + ' 未使用 displayTodoTitle').toContain('displayTodoTitle(')
    }
  })

  for (const kind of ['done', 'cc'] as const) {
    it('②' + kind + ' 页：三类机器键渲染后主标题不含原始键', async () => {
      const rendered = titles(await renderView(kind, rowsOf()), kind)
      expect(rendered).toHaveLength(RAW_INPUTS.length)
      for (const text of rendered) expect(text, '主标题仍含原始键：' + text).not.toMatch(RAW_KEY)
      if (kind === 'done') expect(rendered, '机器键应转成可读标签，可读前缀保留').toEqual(expect.arrayContaining(['退回工作', 'S3 运行闭环', '流程任务']))
    })
  }

  it('③反证：清洗函数换成恒等函数后，②的断言必须变红', async () => {
    vi.resetModules()
    vi.doMock('../utils/processTitle', () => ({
      displayTodoTitle: (title?: string) => String(title ?? ''),
      isRawProcessKey: () => false,
      foldRawKeySubtext: () => '',
    }))
    try {
      const rendered = titles(await renderView('done', [{ id: 'd1', title: RAW_INPUTS[1] }]), 'done')
      expect(rendered[0], '恒等函数下原始键必须重新出现，否则②的断言形同虚设').toMatch(RAW_KEY)
    } finally {
      vi.doUnmock('../utils/processTitle')
      vi.resetModules()
    }
  })
})
