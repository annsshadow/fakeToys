// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #499：OAuth 与验证码请求必须走 SDK 注入的 /oa4rust-api 前缀，
 * 不能裸 fetch('/authentication/...') 导致生产子路径部署 404。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { api } from '@oa4rust/sdk'

const H = vi.hoisted(() => ({
  route: { query: {} as Record<string, unknown>, params: {} as Record<string, unknown> },
  replaced: [] as unknown[],
  init: vi.fn(async () => {}),
  login: vi.fn(async () => { throw new Error('验证码错误') }),
  isAuthenticated: true,
}))

vi.mock('vue-router', () => ({
  useRoute: () => H.route,
  useRouter: () => ({ replace: (t: unknown) => H.replaced.push(t), push: () => {} }),
}))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ init: H.init, login: H.login, isAuthenticated: H.isAuthenticated }),
}))

async function settle(): Promise<void> {
  for (let i = 0; i < 20; i++) { await Promise.resolve(); await nextTick() }
}

let originalLocation: Location
beforeEach(() => {
  api.setBase('/oa4rust-api')
  H.route = { query: {}, params: {} }
  H.replaced = []
  H.init.mockClear()
  originalLocation = window.location
  Object.defineProperty(window, 'location', {
    configurable: true,
    value: { href: '', origin: 'https://web.example.test' },
  })
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, status: 200, json: async () => ({ data: { image: 'aW1n', id: 'cid' } }) })))
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null)
  vi.stubGlobal('requestAnimationFrame', () => 1)
  vi.stubGlobal('cancelAnimationFrame', () => {})
})
afterEach(() => {
  api.setBase('')
  Object.defineProperty(window, 'location', { configurable: true, value: originalLocation })
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

describe('#499 OAuth/验证码 API 前缀', () => {
  it('OAuthCallback 回调请求带 /oa4rust-api 前缀', async () => {
    H.route = { params: { platform: 'qywx' }, query: { code: 'abc', state: 's1' } }
    const { default: OAuthCallback } = await import('../views/OAuthCallback.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(OAuthCallback)
    app.mount(host)
    await settle()
    const calls = (globalThis.fetch as ReturnType<typeof vi.fn>).mock.calls
    expect(calls.length).toBe(1)
    expect(String(calls[0][0])).toContain('/oa4rust-api/authentication/oauth/login/qywx/code/abc?state=s1')
    expect(calls[0][1]).toMatchObject({ credentials: 'include' })
    app.unmount()
    host.remove()
  })

  it('LoginScreen 验证码刷新走 SDK 前缀', async () => {
    const { default: LoginScreen } = await import('./LoginScreen.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(LoginScreen)
    app.config.warnHandler = () => {}
    app.mount(host)
    await settle()
    ;(host.querySelector('#login-username') as HTMLInputElement).value = 'u'
    ;(host.querySelector('#login-username') as HTMLInputElement).dispatchEvent(new Event('input'))
    ;(host.querySelector('#login-password') as HTMLInputElement).value = 'p'
    ;(host.querySelector('#login-password') as HTMLInputElement).dispatchEvent(new Event('input'))
    await nextTick()
    ;(host.querySelector('form.login-form') as HTMLFormElement).dispatchEvent(new Event('submit'))
    await settle()
    const calls = (globalThis.fetch as ReturnType<typeof vi.fn>).mock.calls
    expect(calls.some((c) => String(c[0]).includes('/oa4rust-api/authentication/captcha')), '验证码请求缺少 /oa4rust-api 前缀').toBe(true)
    app.unmount()
    host.remove()
  })

  it('LoginScreen OAuth 跳转 URL 带 /oa4rust-api 前缀', async () => {
    const { default: LoginScreen } = await import('./LoginScreen.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(LoginScreen)
    app.config.warnHandler = () => {}
    app.mount(host)
    await settle()
    const btn = host.querySelector('.oauth-btn') as HTMLButtonElement
    expect(btn).not.toBeNull()
    btn.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await settle()
    expect(window.location.href).toContain('/oa4rust-api/authentication/oauth/login/')
    app.unmount()
    host.remove()
  })
})
