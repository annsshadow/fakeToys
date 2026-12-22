// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R49 页头 meta.title 行为断言（t1008，note 134 #62）。
 *
 * 原断言读 main.ts 源码正则；main.ts 有启动副作用不可整体执行（t862 注释）。
 * 这里沿用 R487.startProcess 的先例：mock createRouter 捕获真实路由表，
 * 立刻用真实 createRouter + createMemoryHistory 建探针并抛哨兵中断后续副作用，
 * 然后对探针 resolve 出来的真实路由记录断言 meta.title（调用参数级行为断言）。
 */
import { describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  probe: null as any,
}))

// main.ts 有副作用不可整体执行：捕获真实路由表后立即中断。
vi.mock('vue-router', async (importOriginal) => {
  const actual = await importOriginal<typeof import('vue-router')>()
  return {
    ...actual,
    createRouter: (opts: any) => {
      H.probe = actual.createRouter({ history: actual.createMemoryHistory(), routes: opts.routes })
      throw new Error('__ROUTES_CAPTURED__')
    },
  }
})

vi.mock('@oa4rust/sdk', () => ({
  api: { setBase: () => {} },
  setWebSocketBase: () => {},
  useSession: () => ({ state: { user: null } }),
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: null } }),
  createThemeProvider: () => ({ init: () => {} }),
}))

vi.mock('@tanstack/vue-query', () => ({
  QueryClient: class QueryClient {
    constructor(_o?: unknown) {}
  },
  VueQueryPlugin: {},
}))

vi.mock('@oa4rust/ui', () => ({}))

async function captureRoutes() {
  let captured = false
  try {
    await import('./main')
  } catch (e: any) {
    captured = e?.message === '__ROUTES_CAPTURED__'
  }
  expect(captured, 'main.ts 的 createRouter 应被捕获').toBe(true)
  expect(H.probe, '探针路由缺失').toBeTruthy()
}

describe('R49 页头 meta.title 与侧栏语义同步（真实路由记录）', () => {
  it('权威路径页头同步新文案，旧文案归零', async () => {
    await captureRoutes()
    const titles: Array<[string, string]> = [
      ['/content/documents', '内容中心 · 文档'],
      ['/admin/log-viewer', '日志与审计'],
      ['/content/channels', '内容中心 · 栏目'],
    ]
    for (const [path, title] of titles) {
      const resolved = H.probe.resolve(path)
      expect(resolved.matched.length, path + ' 路由未注册').toBeGreaterThan(0)
      expect(resolved.meta.title, path + ' meta.title 未同步为 ' + title).toBe(title)
    }
    expect(H.probe.resolve('/content/documents').meta.title, '旧文档页头残留').not.toBe('内容中心 · 我的文档')
    expect(H.probe.resolve('/admin/log-viewer').meta.title, '旧日志页头残留').not.toBe('运行概览')
  })
})
