// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R228 登录失败消息可播报（WCAG 2.1 AA / 4.1.3 Status Messages）——真挂载行为断言。
 *
 * 原契约读 LoginScreen.vue 源码正则，只能证明“属性写在标签上”：标签一重排、
 * 插值一挪位就失效，也不证明用户真的得到可播报的 live region。
 *
 * 收口：真挂载组件，让 session.login 拒绝，断言实际 DOM：
 *  ① 失败前无错误容器，失败后动态插入且 role=alert；
 *  ② 同一容器 aria-live=assertive（兼容不映射 role 的辅助技术）；
 *  ③ 容器文本是服务端错误原文（保留 error 插值，没有被语义属性替换）。
 */
import { createApp, nextTick, type App } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const { login } = vi.hoisted(() => ({ login: vi.fn() }))

vi.mock('@oa4rust/sdk', () => ({
  resolveLandingPath: () => '/',
  resolveSafeRedirect: () => '/',
}))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: null }, login }),
}))
vi.mock('vue-router', () => ({
  useRouter: () => ({ push: () => {}, replace: () => {}, resolve: () => ({ name: 'Home' }) }),
  useRoute: () => ({ query: {}, params: {} }),
}))

let app: App | null = null
let host: HTMLDivElement | null = null

async function flush(): Promise<void> {
  for (let i = 0; i < 5; i++) await nextTick()
  await new Promise((resolve) => setTimeout(resolve, 0))
  await nextTick()
}

async function mountLogin(): Promise<void> {
  const { default: LoginScreen } = await import('./LoginScreen.vue')
  host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp(LoginScreen)
  app.config.warnHandler = () => {}
  app.mount(host)
  await flush()
}

async function submitLogin(): Promise<void> {
  const username = host!.querySelector<HTMLInputElement>('#login-username')!
  const password = host!.querySelector<HTMLInputElement>('#login-password')!
  username.value = 'alice'
  username.dispatchEvent(new Event('input'))
  password.value = 'secret'
  password.dispatchEvent(new Event('input'))
  await flush()
  host!.querySelector('form.login-form')!.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
  await flush()
}

beforeEach(() => {
  login.mockReset()
  login.mockRejectedValue(new Error('用户名或密码错误'))
  // canvas 2d 上下文在 jsdom 下返回 null；粒子动画会调用 getContext('2d')，stub 成 no-op。
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({
    setTransform: () => {},
    clearRect: () => {},
    beginPath: () => {},
    moveTo: () => {},
    lineTo: () => {},
    stroke: () => {},
    fillRect: () => {},
    arc: () => {},
    fill: () => {},
  } as unknown as CanvasRenderingContext2D)
  vi.stubGlobal('requestAnimationFrame', () => 1)
  vi.stubGlobal('cancelAnimationFrame', () => {})
})

afterEach(() => {
  app?.unmount()
  app = null
  host?.remove()
  host = null
  vi.restoreAllMocks()
  vi.unstubAllGlobals()
})

describe('登录失败消息可播报（R228 / WCAG 4.1.3，真挂载）', () => {
  it('失败提示容器使用 role=alert，读屏器会立即播报', async () => {
    await mountLogin()
    expect(host!.querySelector('.error-msg'), '登录失败前不应渲染错误容器').toBeNull()
    await submitLogin()
    const alert = host!.querySelector('.error-msg')
    expect(alert, '登录失败后应动态插入错误容器').not.toBeNull()
    expect(alert!.getAttribute('role'), '动态插入的错误消息必须声明 alert 角色').toBe('alert')
  })

  it('失败提示容器声明 aria-live=assertive，兼容不映射 role 的辅助技术', async () => {
    await mountLogin()
    await submitLogin()
    const alert = host!.querySelector('.error-msg')
    expect(alert, '登录失败后应动态插入错误容器').not.toBeNull()
    expect(alert!.getAttribute('aria-live'), '动态插入的错误消息应有 assertive live region').toBe('assertive')
  })

  it('失败提示仍渲染 error 文本，而不是被语义属性替换掉', async () => {
    await mountLogin()
    login.mockRejectedValueOnce(new Error('账号已被锁定，请联系管理员'))
    await submitLogin()
    const alert = host!.querySelector('.error-msg')
    expect(alert, '登录失败后应动态插入错误容器').not.toBeNull()
    expect(alert!.textContent?.trim(), '容器内必须仍插值服务端错误原文').toBe('账号已被锁定，请联系管理员')
  })
})
