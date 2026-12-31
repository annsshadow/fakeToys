// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R208 登录验证码刷新控件的键盘可达性契约（WCAG 2.1.1 Keyboard / 4.1.2 Name,Role,Value / 1.1.1）。
 *
 * 缺陷证据：LoginScreen.vue 的验证码图片曾是 `<img @click="refreshCaptcha">`：
 *   ① <img> 不可 Tab 聚焦、不响应 Enter/Space，键盘用户根本无法刷新验证码；
 *   ② 无 role / 可访问名，读屏用户不知道图片可点击、更不知道点击会刷新；
 *   ③ 验证码看不清时登录流程没有其它刷新入口——这是登录的硬阻断。
 *
 * t707：判据从「读 LoginScreen.vue 模板文本」改为「真挂载 LoginScreen 后断言 DOM 与行为」。
 * 六个原断言（控件存在 / 原生 button / type=button / aria-label / img 不带 @click / img 有 alt）
 * 全部可行为化，旧源码断言删除；覆盖者就是本文件的两支行为用例。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

vi.mock('@oa4rust/sdk', () => ({
  api: { resolveDownloadUrl: (p: string) => p },
  resolveLandingPath: (p: string) => p,
  resolveSafeRedirect: (q: unknown) => q,
}))
vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({
    login: vi.fn(async () => {
      throw new Error('captcha required')
    }),
  }),
}))
vi.mock('vue-router', () => ({
  useRouter: () => ({ replace: vi.fn(), resolve: () => ({ name: 'Login' }) }),
  useRoute: () => ({ query: {} }),
}))

let fetchMock: ReturnType<typeof vi.fn>

async function settle(rounds = 60): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

/** 挂载真实 LoginScreen，并让一次登录失败把验证码区带出来 */
async function mountWithCaptcha(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: LoginScreen } = await import('../../../../packages/ui/src/components/LoginScreen.vue')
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

  return { host, unmount: () => { app.unmount(); host.remove() } }
}

function captchaButton(host: HTMLElement): HTMLButtonElement {
  const button = host.querySelector('button[aria-label="刷新验证码"]') as HTMLButtonElement | null
  if (!button) throw new Error('验证码区没有刷新按钮（登录失败后应出现）')
  return button
}

describe('登录验证码刷新控件键盘可达性（WCAG 2.1.1 / 4.1.2 / 1.1.1）', () => {
  beforeEach(() => {
    fetchMock = vi.fn(async () => ({
      ok: true,
      json: async () => ({ data: { image: 'AAA', id: 'cap-1' } }),
    }))
    vi.stubGlobal('fetch', fetchMock)
    document.body.innerHTML = ''
  })
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('登录失败（captcha）后出现原生 button：type=button、有可访问名、点击真的刷新', async () => {
    const { host, unmount } = await mountWithCaptcha()
    try {
      const button = captchaButton(host)
      expect(button.tagName, '刷新控件不是原生 button').toBe('BUTTON')
      expect(button.getAttribute('type'), '缺 type=button 会误触登录提交').toBe('button')
      expect(button.getAttribute('aria-label')?.trim(), '缺可访问名').toBeTruthy()

      const before = fetchMock.mock.calls.length
      button.click()
      await settle(10)

      expect(fetchMock.mock.calls.length, '点击刷新控件没有重新取验证码').toBe(before + 1)
      expect(
        (host.querySelector('img.captcha-img') as HTMLImageElement).getAttribute('src'),
      ).toContain('data:image/png;base64,AAA')
    } finally {
      unmount()
    }
  })

  it('验证码图片本身不是鼠标专属入口：自身无 click 监听，图片有文本替代', async () => {
    const { host, unmount } = await mountWithCaptcha()
    try {
      const img = host.querySelector('img.captcha-img') as HTMLImageElement
      expect(img, '验证码图片不应消失').not.toBeNull()
      expect(img.getAttribute('alt')?.trim(), '图片缺 alt（1.1.1）').toBeTruthy()

      const before = fetchMock.mock.calls.length
      // 不冒泡的 click 只打在 img 自己身上：它若有专属处理器就会被触发。
      img.dispatchEvent(new MouseEvent('click', { bubbles: false }))
      await settle(10)
      expect(fetchMock.mock.calls.length, 'img 自己挂了 click 处理器（鼠标专属入口）').toBe(before)
    } finally {
      unmount()
    }
  })
})
