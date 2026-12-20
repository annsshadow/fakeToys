// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
/**
 * 登录落地页契约：/dashboard 已裁撤，登录成功与 OAuth 回调都不得再跳过去。
 * R193 锁定的是 resolveSafeRedirect 的同源防护默认值；本契约只在其后追加落地层收敛，不改 R193。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createMemoryHistory, createRouter } from 'vue-router'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { DEFAULT_LANDING, resolveLandingPath } from './safeRedirect'

const H = vi.hoisted(() => ({
  route: { query: {} as Record<string, unknown>, params: {} as Record<string, unknown> },
  replaced: [] as unknown[],
  authenticated: true,
  fetchOk: true,
}))

vi.mock('vue-router', async (importOriginal) => {
  const actual = await importOriginal<typeof import('vue-router')>()
  return {
    ...actual,
    useRoute: () => H.route,
    useRouter: () => ({
      replace: (target: unknown) => {
        H.replaced.push(target)
      },
      // 只认审批待办为已注册：/dashboard 已裁撤，resolve 无名。
      resolve: (path: string) => ({ name: path === '/approval/todo' ? 'Approval' : undefined }),
    }),
  }
})

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({
    login: vi.fn(async () => {}),
    init: vi.fn(async () => {}),
    isAuthenticated: H.authenticated,
  }),
}))

const mainPath = resolve(import.meta.dirname, '../../../apps/desktop/src/main.ts')

async function settle(rounds = 50): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mount(component: unknown): Promise<() => void> {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(component as never)
  app.mount(host)
  await settle()
  return () => {
    app.unmount()
    host.remove()
  }
}

async function mountLogin(): Promise<void> {
  // @ts-expect-error Vite 运行时能解析 .vue；core 的 tsconfig 不含 vue 类型声明
  const { default: LoginScreen } = await import('../../ui/src/components/LoginScreen.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(LoginScreen)
  app.mount(host)
  await settle()
  const username = host.querySelector('#login-username') as HTMLInputElement
  const password = host.querySelector('#login-password') as HTMLInputElement
  username.value = 'u'
  username.dispatchEvent(new Event('input'))
  password.value = 'p'
  password.dispatchEvent(new Event('input'))
  await nextTick()
  ;(host.querySelector('form.login-form') as HTMLFormElement).dispatchEvent(new Event('submit'))
  await settle()
  app.unmount()
  host.remove()
}

async function mountOAuth(): Promise<void> {
  // @ts-expect-error 同上
  const { default: OAuthCallback } = await import('../../ui/src/views/OAuthCallback.vue')
  const unmount = await mount(OAuthCallback)
  unmount()
}

beforeEach(() => {
  H.route = { query: {}, params: {} }
  H.replaced = []
  H.authenticated = true
  H.fetchOk = true
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: H.fetchOk, status: 200 })))
  document.body.innerHTML = ''
})

function isUsableWithRouter(router: ReturnType<typeof createRouter>, path: string): boolean {
  const resolved = router.resolve(path)
  return typeof resolved.name === 'string' && resolved.name !== 'Login'
}

describe('登录落地页必须是已注册路由', () => {
  it('默认落地页是工作台今日，桌面路由表已注册且不再有 /dashboard', () => {
    expect(DEFAULT_LANDING).toBe('/workbench/today')
    // 保留源码判据：main.ts 有副作用（建 app），不可 import；路由表行为需要整 app 启动。
    const mainSource = readFileSync(mainPath, 'utf8')
    expect(mainSource).toContain("path: '/workbench/today'")
    expect(mainSource).not.toContain("path: '/dashboard'")
  })

  it('已注册且非登录页的目标原样保留', () => {
    expect(resolveLandingPath('/approval/todo', () => true)).toBe('/approval/todo')
  })

  it('未知/已裁撤目标与登录页自身都回落到默认落地页', () => {
    expect(resolveLandingPath('/dashboard', () => false)).toBe(DEFAULT_LANDING)
    expect(resolveLandingPath('/login', (path) => path !== '/login')).toBe(DEFAULT_LANDING)
  })

  it('真实 router：catch-all 命中的未知路径没有路由名，工作台有', () => {
    const router = createRouter({
      history: createMemoryHistory(),
      routes: [
        { path: '/login', name: 'Login', component: { render: () => null } },
        { path: '/workbench/today', name: 'WorkbenchToday', component: { render: () => null } },
        { path: '/:pathMatch(.*)*', redirect: '/login' },
      ],
    })
    expect(isUsableWithRouter(router, '/workbench/today')).toBe(true)
    expect(isUsableWithRouter(router, '/dashboard')).toBe(false)
    expect(isUsableWithRouter(router, '/login')).toBe(false)
  })

  it('LoginScreen 接线（行为）：已裁撤目标回落地页，已注册目标保留', async () => {
    H.route = { query: { redirect: '/dashboard' }, params: {} }
    await mountLogin()
    expect(H.replaced, '/dashboard 已裁撤，必须回落地页').toEqual(['/workbench/today'])

    H.replaced = []
    H.route = { query: { redirect: '/approval/todo' }, params: {} }
    await mountLogin()
    expect(H.replaced).toEqual(['/approval/todo'])
  })

  it('OAuth 回调（行为）：登录成功回 DEFAULT_LANDING，不回 /dashboard', async () => {
    H.route = { params: { platform: 'wechat' }, query: { code: 'c', state: 's' } }
    await mountOAuth()
    expect(H.replaced).toEqual([DEFAULT_LANDING])
    expect(H.replaced).not.toContain('/dashboard')
  })

  it('已登录用户经未知路径重定向到登录页时由守卫送回工作台', () => {
    // 保留源码判据：同上，路由守卫只能在整 app 启动时行为化。
    const mainSource = readFileSync(mainPath, 'utf8')
    expect(mainSource).toContain("if (to.name === 'Login' && to.redirectedFrom)")
    expect(mainSource).toContain("if (session.isAuthenticated) return { name: 'WorkbenchToday' }")
  })
})
