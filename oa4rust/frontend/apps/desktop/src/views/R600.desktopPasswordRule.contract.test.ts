// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R600 桌面个人中心修改密码契约（行为断言版，t813 / note 088 #22）：
 * - 规则说明 role=note + placeholder（真挂载 DOM 断言）；
 * - 本地校验先于请求、规则与后端同源、边界 6/64/65/纯字母数字（真挂载填表断言）；
 * - 已知英文错误中文化、未登记原文保留、R328 D1 type:error 不弹成功不清表单（真挂载 mock 响应）；
 * 原「源码抽取 + new Function 真执行」与内存变异元测试已删除，覆盖者见 note 144+。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  puts: [] as Array<{ url: string; body: any }>,
  posts: [] as Array<{ url: string; body: any }>,
  putResponse: { type: 'success', data: {} } as any,
  toasts: [] as Array<{ kind: 'success' | 'error'; text: string }>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (url: string) => {
      if (url.includes('signature')) return Promise.resolve({ type: 'success', data: { signatures: [] } })
      return Promise.resolve({ type: 'success', data: {} })
    },
    post: (url: string, body?: any) => { H.posts.push({ url, body }); return Promise.resolve({ type: 'success', data: {} }) },
    put: (url: string, body?: any) => { H.puts.push({ url, body }); return Promise.resolve(H.putResponse) },
    upload: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
  },
  ApiError: class ApiError extends Error {
    status = 0
    payload?: unknown
    constructor(message: string, status = 0, payload?: unknown) {
      super(message)
      this.status = status
      this.payload = payload
    }
  },
  extractErrorMessage: (payload: any) =>
    payload?.type === 'error' ? String(payload?.message ?? payload?.prompt ?? '') : '',
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { unique: 'u-r600', name: '测试用户', roles: [] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(false)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn?.() } catch (err) { error.value = err }
    })
    return { data, error, isLoading, isError: ref(false), isFetching: ref(false), refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
  useMutation: (opts: any) => ({
    mutate: async (data: any, callbacks?: any) => {
      try {
        const resp = await opts.mutationFn?.(data)
        opts.onSuccess?.(resp)
        callbacks?.onSuccess?.(resp)
        opts.onSettled?.(resp)
        callbacks?.onSettled?.(resp)
      } catch (err) {
        opts.onError?.(err)
        callbacks?.onError?.(err)
        opts.onSettled?.(undefined, err)
        callbacks?.onSettled?.(undefined, err)
      }
    },
    isPending: ref(false),
  }),
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (m: string) => H.toasts.push({ kind: 'success', text: m }),
    error: (m: string) => H.toasts.push({ kind: 'error', text: m }),
  },
}))
vi.mock('../utils/localPrompt', () => ({ LocalPromptHost: { template: '<div data-testid="local-prompt-host" />' } }))
vi.mock('../views/ListLoadError.vue', () => ({ default: { template: '<div data-testid="list-load-error" />', props: ['mode', 'message'] } }))
vi.mock('../views/listQuery', () => ({ describeListError: (e: any) => String(e?.message ?? e ?? '') }))

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('../views/Personal.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('ListLoadError', { template: '<div />' })
  app.mount(host)
  await settle()
  return { host, app }
}
async function settle(): Promise<void> {
  for (let i = 0; i < 80; i++) { await Promise.resolve(); await nextTick() }
}
function setInput(host: HTMLElement, id: string, value: string): void {
  const el = host.querySelector('#' + id) as HTMLInputElement
  el.value = value
  el.dispatchEvent(new Event('input'))
}
function fillPassword(host: HTMLElement, oldPwd: string, newPwd: string, confirmPwd = newPwd): void {
  setInput(host, 'oldPwd', oldPwd)
  setInput(host, 'newPwd', newPwd)
  setInput(host, 'confirmPwd', confirmPwd)
}
function submitPassword(host: HTMLElement): void {
  const form = host.querySelector('form.pwd-form') as HTMLFormElement
  form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
}
function pwdError(host: HTMLElement): string {
  return (host.querySelector('[data-testid="personal-password"] [data-oa-field-error]') as HTMLElement)?.textContent ?? ''
}

beforeEach(() => {
  H.puts = []; H.posts = []; H.toasts = []
  H.putResponse = { type: 'success', data: {} }
})
afterEach(() => { document.body.innerHTML = '' })

describe('R600 桌面修改密码规则契约：真挂载行为', () => {
  it('①规则说明 role=note + placeholder 写明 6-64 位含字母和数字', async () => {
    const { host, app } = await mountView()
    const hint = host.querySelector('[data-testid="personal-password-hint"]') as HTMLElement
    expect(hint.getAttribute('role')).toBe('note')
    expect(hint.textContent).toContain('新密码需为 6-64 位，且同时包含字母和数字。')
    expect((host.querySelector('#newPwd') as HTMLInputElement).getAttribute('placeholder')).toBe('6-64 位，含字母和数字')
    app.unmount()
  })

  it('②本地校验先于请求：非法密码不发请求且错误可见', async () => {
    const { host, app } = await mountView()
    fillPassword(host, 'old12', 'abcdefgh') // 纯字母
    submitPassword(host)
    await settle()
    expect(H.puts).toHaveLength(0)
    expect(pwdError(host)).toBe('新密码需同时包含字母和数字')
    app.unmount()
  })

  it('③规则与后端同源：长度/字母数字/不得等于当前密码/合法', async () => {
    const { host, app } = await mountView()
    fillPassword(host, 'old12', 'ab12')
    submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码长度需为 6-64 位')
    fillPassword(host, 'old12', 'abcdefgh')
    submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码需同时包含字母和数字')
    fillPassword(host, 'same12', 'same12')
    submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码不能与当前密码相同')
    expect(H.puts).toHaveLength(0)
    fillPassword(host, 'old12', 'new123')
    submitPassword(host); await settle()
    expect(H.puts).toHaveLength(1)
    expect(H.puts[0].url).toContain('/person/password')
    app.unmount()
  })

  it('④两条已知英文错误中文化，未登记原文原样保留', async () => {
    const { host, app } = await mountView()
    H.putResponse = { type: 'error', message: 'password length must be between 6 and 64' }
    fillPassword(host, 'old12', 'new123'); submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码长度需为 6-64 位')
    H.putResponse = { type: 'error', message: 'password must contain at least one letter and one digit' }
    fillPassword(host, 'old12', 'new456'); submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码需同时包含字母和数字')
    H.putResponse = { type: 'error', message: 'old password mismatch' }
    fillPassword(host, 'old12', 'new789'); submitPassword(host); await settle()
    expect(pwdError(host)).toBe('old password mismatch')
    app.unmount()
  })

  it('⑤R328 D1：HTTP 200 + type:error 不弹成功、不清表单、错误可见', async () => {
    const { host, app } = await mountView()
    H.putResponse = { type: 'error', message: 'old password mismatch' }
    fillPassword(host, 'old12', 'new123')
    submitPassword(host)
    await settle()
    expect(H.toasts.filter((t) => t.kind === 'success')).toEqual([])
    expect((host.querySelector('#newPwd') as HTMLInputElement).value).toBe('new123')
    expect(pwdError(host)).toBe('old password mismatch')
    expect(H.toasts.some((t) => t.kind === 'error' && t.text === 'old password mismatch')).toBe(true)
    app.unmount()
  })

  it('⑥边界：正好 6 位与正好 64 位通过（发请求）', async () => {
    const { host, app } = await mountView()
    fillPassword(host, 'old12', 'ab12cd'); submitPassword(host); await settle()
    expect(H.puts).toHaveLength(1)
    expect(pwdError(host)).toBe('')
    H.puts = []
    fillPassword(host, 'old12', 'a1' + 'x'.repeat(62)); submitPassword(host); await settle()
    expect(H.puts).toHaveLength(1)
    expect(pwdError(host)).toBe('')
    app.unmount()
  })

  it('⑦边界：65 位被长度规则拒绝', async () => {
    const { host, app } = await mountView()
    fillPassword(host, 'old12', 'a1' + 'x'.repeat(63))
    submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码长度需为 6-64 位')
    expect(H.puts).toHaveLength(0)
    app.unmount()
  })

  it('⑧边界：纯字母与纯数字都被字母数字规则拒绝', async () => {
    const { host, app } = await mountView()
    fillPassword(host, 'old12', 'abcdefgh'); submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码需同时包含字母和数字')
    fillPassword(host, 'old12', '12345678'); submitPassword(host); await settle()
    expect(pwdError(host)).toBe('新密码需同时包含字母和数字')
    expect(H.puts).toHaveLength(0)
    app.unmount()
  })
})
