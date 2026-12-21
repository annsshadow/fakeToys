// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R59（note 134 #59）路由注册表行为断言。
 *
 * 原 `AppShell.navIntegrity.contract.test.ts` 用正则读 main.ts 源码判断「导航项/移动端 tab
 * 是否已注册」。main.ts 导入即启动整个应用，不能整体执行；沿用 R487.startProcess 与
 * R49.pcLabels.mainTitle 的先例：mock `createRouter` 捕获真实路由表后抛哨兵中断副作用，
 * 再用真实 `createRouter + createMemoryHistory` 建探针，对真实路由记录逐条断言。
 */
import { beforeAll, describe, expect, it, vi } from 'vitest'
import { pcPrimaryNavGroups } from '@oa4rust/ui/components/pcPrimaryNav'

const H = vi.hoisted(() => ({
  probe: null as any,
}))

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

/** 与 AppShell 移动端底部导航（AppShell.navIntegrity 真挂载用例）保持一致。 */
const MOBILE_TABS = ['/workbench/today', '/approval/todo', '/content/files', '/personal']

beforeAll(async () => {
  let captured = false
  try {
    await import('./main')
  } catch (e: any) {
    captured = e?.message === '__ROUTES_CAPTURED__'
  }
  expect(captured, 'main.ts 的 createRouter 应被捕获').toBe(true)
  expect(H.probe, '探针路由缺失').toBeTruthy()
})

function expectRegistered(path: string) {
  const resolved = H.probe.resolve(path)
  expect(resolved.matched.length, path + ' 未注册').toBeGreaterThan(0)
  const leaf = resolved.matched[resolved.matched.length - 1]
  expect(leaf.path, path + ' 未解析到自身路由记录').toBe(path)
}

describe('R59 导航项与移动端 tab 均在 main.ts 真实路由表注册（无死链）', () => {
  it('每个导航项都 resolve 到自身路径的真实路由记录', () => {
    const navPaths = [...new Set(pcPrimaryNavGroups.flatMap((group) => group.items.map((item) => item.path)))]
    expect(navPaths.length).toBeGreaterThan(0)
    for (const p of navPaths) expectRegistered(p)
  })

  it('移动端底部导航 4 条路径都注册', () => {
    expect(MOBILE_TABS.length).toBe(4)
    for (const p of MOBILE_TABS) expectRegistered(p)
  })
})
