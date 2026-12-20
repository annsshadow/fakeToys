// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

// @vitest-environment jsdom
import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'
import { resolveSafeRedirect } from './safeRedirect'

const H = vi.hoisted(() => ({
  redirect: '/dashboard',
  replaced: [] as unknown[],
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: { redirect: H.redirect } }),
  useRouter: () => ({
    replace: (target: unknown) => {
      H.replaced.push(target)
    },
    resolve: (path: string) => ({ name: path === '/dashboard' ? 'Dashboard' : 'Other' }),
  }),
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ login: vi.fn(async () => {}) }),
}))

/**
 * 登录回跳必须留在同源站内。浏览器解析 URL 时把反斜杠与双斜杠等价处理，
 * '/\\evil.example' 看似站内相对路径，router.replace 后却会落到外部源。
 * 用 WHATWG URL 实际计算落地点，验证 helper 不会把用户带离本站。
 */
const base = 'https://oa.invalid/oa4rust/'
const baseOrigin = new URL(base).origin

function leavesOrigin(candidate: string): boolean {
  try {
    return new URL(candidate, base).origin !== baseOrigin
  } catch {
    return true
  }
}

describe('login redirect must stay on-origin', () => {
  it('falls back for off-origin targets even when they look like relative paths', () => {
    const offOrigin = [
      '//evil.example',
      '/\\evil.example',
      '/\\/evil.example',
      '/\t/evil.example',
      'https://evil.example/login',
      'javascript:alert(1)',
    ]
    for (const candidate of offOrigin) {
      expect(leavesOrigin(candidate), `fixture must actually leave the origin: ${candidate}`).toBe(true)
      expect(resolveSafeRedirect(candidate), `must not navigate to: ${candidate}`).toBe('/dashboard')
    }
  })

  it('preserves legitimate in-app deep links including query and fragment', () => {
    for (const candidate of ['/dashboard', '/bbs?board=1#top', '/']) {
      expect(resolveSafeRedirect(candidate)).toBe(candidate)
    }
  })

  it('handles vue-router repeatable query values and non-string inputs', () => {
    expect(resolveSafeRedirect(['/dashboard', '/\\evil.example'])).toBe('/dashboard')
    expect(resolveSafeRedirect(['/bbs'])).toBe('/bbs')
    expect(resolveSafeRedirect(undefined)).toBe('/dashboard')
    expect(resolveSafeRedirect(42)).toBe('/dashboard')
  })

  it('is wired into the login screen: off-origin redirect falls back, in-app deep link kept', async () => {
    // 旧守卫是 startsWith('/') && !startsWith('//')：`/\\evil.example` 能过它却跑去外站。
    // 真挂载后看路由实际收到的替换目标，正好把「已接线」与「旧守卫已不在」一起证明。
    for (const evil of ['//evil.example', '/\\evil.example', 'https://evil.example/login']) {
      expect(await loginRedirect(evil), `unexpected navigation for ${evil}`).toEqual(['/dashboard'])
    }
    expect(await loginRedirect('/bbs?board=1#top')).toEqual(['/bbs?board=1#top'])
  })

  async function loginRedirect(redirect: string): Promise<unknown[]> {
    H.redirect = redirect
    H.replaced = []
    // @ts-expect-error Vite 运行时能解析 .vue；core 的 tsconfig 不含 vue 类型声明
    const { default: LoginScreen } = await import('../../ui/src/components/LoginScreen.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(LoginScreen)
    app.mount(host)
    for (let i = 0; i < 30; i++) {
      await Promise.resolve()
      await nextTick()
    }
    const username = host.querySelector('#login-username') as HTMLInputElement
    const password = host.querySelector('#login-password') as HTMLInputElement
    username.value = 'u'
    username.dispatchEvent(new Event('input'))
    password.value = 'p'
    password.dispatchEvent(new Event('input'))
    await nextTick()
    ;(host.querySelector('form.login-form') as HTMLFormElement).dispatchEvent(new Event('submit'))
    for (let i = 0; i < 40; i++) {
      await Promise.resolve()
      await nextTick()
    }
    app.unmount()
    host.remove()
    return H.replaced
  }
})
