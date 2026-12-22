// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 登录落地页路由表与守卫行为断言（t1028，note 134 #48）。
 *
 * 原契约读 main.ts 源码文本；main.ts 有启动副作用不可整体 import（t862 注释）。
 * 这里沿用 R49/R487 先例：mock createRouter 用真实 createRouter + createMemoryHistory
 * 建探针并让 main.ts 继续注册 beforeEach；在 createApp 处用哨兵中断。随后：
 *  ① 对探针 resolve 真实路由记录断言 /workbench/today 已注册、/dashboard 已裁撤；
 *  ② 直接调用 main.ts 注册的真实守卫函数，断言其决策（不触发懒加载组件）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  probe: null as any,
  guards: [] as Array<(to: any) => unknown>,
  session: {
    init: vi.fn(async () => {}),
    isAuthenticated: true,
    state: { user: { roles: [] as string[] } },
  },
}))

vi.mock('vue-router', async (importOriginal) => {
  const actual = await importOriginal<typeof import('vue-router')>()
  return {
    ...actual,
    createWebHistory: () => ({}),
    createRouter: (opts: any) => {
      const probe = actual.createRouter({ history: actual.createMemoryHistory(), routes: opts.routes })
      const register = probe.beforeEach.bind(probe)
      probe.beforeEach = (fn: any) => {
        H.guards.push(fn)
        return register(fn)
      }
      H.probe = probe
      return probe
    },
  }
})

vi.mock('vue', async (importOriginal) => {
  const actual = await importOriginal<typeof import('vue')>()
  return {
    ...actual,
    createApp: () => {
      throw new Error('__APP_BOOT_CAPTURED__')
    },
  }
})

vi.mock('pinia', () => ({ createPinia: () => ({}) }))
vi.mock('@oa4rust/sdk', () => ({ api: { setBase: () => {} }, setWebSocketBase: () => {} }))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => H.session,
  createThemeProvider: () => ({ init: () => {} }),
}))
vi.mock('@tanstack/vue-query', () => ({
  QueryClient: class QueryClient {},
  VueQueryPlugin: {},
}))
vi.mock('@oa4rust/ui', () => ({}))
vi.mock('@oa4rust/ui/components/AppShell.vue', () => ({ default: { render: () => null } }))
vi.mock('@oa4rust/ui/components/LoginScreen.vue', () => ({ default: { render: () => null } }))
vi.mock('@oa4rust/ui/views/OAuthCallback.vue', () => ({ default: { render: () => null } }))
vi.mock('./utils/routeAnnouncer', () => ({ createRouteAnnouncer: () => ({ announce: () => {} }) }))
vi.mock('./views/listQuery', () => ({ shouldRetryQuery: () => false }))

let booted: Promise<any> | null = null

async function bootRouter(): Promise<any> {
  booted ??= (async () => {
    let captured = false
    try {
      await import('./main')
    } catch (e: any) {
      captured = e?.message === '__APP_BOOT_CAPTURED__'
    }
    expect(captured, 'main.ts 应在 createApp 前被中断').toBe(true)
    expect(H.probe, '探针路由缺失').toBeTruthy()
    return H.probe
  })()
  return booted
}

beforeEach(() => {
  H.session.isAuthenticated = true
  H.session.state.user.roles = []
})

describe('登录落地页路由表与守卫（真实 router / 真实守卫）', () => {
  it('路由表：/workbench/today 已注册，/dashboard 已裁撤', async () => {
    const router = await bootRouter()
    expect(router.resolve('/workbench/today').name).toBe('WorkbenchToday')
    expect(router.resolve('/dashboard').name).toBeUndefined()
  })

  it('守卫：已登录用户经未知路径重定向到登录页时回工作台', async () => {
    await bootRouter()
    const guard = H.guards[0]
    expect(guard, 'main.ts 未注册 beforeEach').toBeTypeOf('function')
    const result = await guard({ name: 'Login', path: '/login', fullPath: '/login', meta: {}, redirectedFrom: { path: '/dashboard' } })
    expect(result).toEqual({ name: 'WorkbenchToday' })
  })

  it('守卫：未登录访问工作台被送到登录页并带 redirect', async () => {
    await bootRouter()
    H.session.isAuthenticated = false
    const result = await H.guards[0]({ name: 'WorkbenchToday', path: '/workbench/today', fullPath: '/workbench/today', meta: {} })
    expect(result).toEqual({ name: 'Login', query: { redirect: '/workbench/today' } })
  })

  it('守卫：非 admin 访问管理区被送回工作台', async () => {
    await bootRouter()
    const result = await H.guards[0]({ name: 'LogViewerApp', path: '/admin/log-viewer', fullPath: '/admin/log-viewer', meta: {} })
    expect(result).toEqual({ name: 'WorkbenchToday' })
  })
})
