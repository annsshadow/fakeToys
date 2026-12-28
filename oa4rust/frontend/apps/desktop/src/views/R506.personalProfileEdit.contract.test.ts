// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R506：个人中心资料自助编辑（姓名/手机/邮箱）走已存在的 PUT /personal/update。
 * t773：原 ⑤（内存变异元测试：切出 dirtyProfileFields、改源码再执行）删除；
 * 覆盖者 = 外部注入证明（把「未改就不提交」判断改坏 → ② 精确红 → 还原 SHA 一致，见 note 128）。
 * ①–④ 本来就是真挂载行为断言，原样保留。
 */
// @vitest-environment jsdom
import { createApp, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  puts: [] as Array<{ path: string; body: unknown }>,
  updateResponse: { type: 'success', data: { name: 'admin', mobile: '', email: '' } } as any,
  putError: '',
  initCalls: [] as boolean[],
  invalidated: [] as any[],
  info: { name: 'admin', mobile: '', email: '' } as any,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path === '/personal/info') return Promise.resolve({ type: 'success', data: H.info })
      if (path === '/person/signature/list') return Promise.resolve({ type: 'success', data: { signatures: [] } })
      if (path.startsWith('/person/empower/list')) return Promise.resolve({ type: 'success', data: [], count: 0 })
      return Promise.resolve({ type: 'success', data: [] })
    },
    put: (path: string, body: unknown) => {
      H.puts.push({ path, body })
      if (H.putError) return Promise.reject(new Error(H.putError))
      return Promise.resolve(H.updateResponse)
    },
    post: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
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
  useSession: () => ({
    state: { user: { name: 'admin', unique: 'admin', mobile: '', email: '' } },
    init: (force?: boolean) => {
      H.initCalls.push(Boolean(force))
      return Promise.resolve()
    },
  }),
}))

vi.mock('../utils/toast', () => ({ toast: { success: () => {}, error: () => {} } }))
vi.mock('../utils/localPrompt', () => ({ LocalPromptHost: { name: 'LocalPromptHost', template: '<div />' } }))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({
    state: { user: { name: 'admin', unique: 'admin', mobile: '', email: '' } },
    init: (force?: boolean) => {
      H.initCalls.push(Boolean(force))
      return Promise.resolve()
    },
  }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => {
      if (opts.enabled && opts.enabled.value === false) return
      isLoading.value = true
      try {
        data.value = await opts.queryFn()
        error.value = null
      } catch (e) {
        error.value = e
      } finally {
        isLoading.value = false
      }
    }
    void Promise.resolve().then(run)
    return { data, error, isLoading, refetch: run }
  },
  useMutation: () => ({ mutate: () => {} }),
  useQueryClient: () => ({
    invalidateQueries: (arg: any) => {
      H.invalidated.push(arg)
      return Promise.resolve()
    },
  }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

async function mountView() {
  const { default: View } = await import('./Personal.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await settle()
  return { host, app }
}

function setInput(host: HTMLElement, id: string, value: string): void {
  const el = host.querySelector('#' + id) as HTMLInputElement
  if (!el) throw new Error('未找到输入框: ' + id)
  el.value = value
  el.dispatchEvent(new Event('input'))
}

function submitForm(host: HTMLElement): void {
  const form = host.querySelector('.profile-form') as HTMLFormElement
  if (!form) throw new Error('未找到资料编辑表单')
  form.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
}

function clickText(host: HTMLElement, text: string): void {
  const btn = (Array.from(host.querySelectorAll('button')) as HTMLButtonElement[]).find((b) =>
    (b.textContent ?? '').includes(text),
  )
  if (!btn) throw new Error('未找到按钮: ' + text)
  btn.click()
}

beforeEach(() => {
  H.puts.length = 0
  H.initCalls.length = 0
  H.invalidated.length = 0
  H.putError = ''
  H.updateResponse = { type: 'success', data: { name: 'admin', mobile: '', email: '' } }
})

describe('R506 个人中心资料自助编辑', () => {
  it('① 我的资料区有编辑入口，默认收起表单', async () => {
    const { host, app } = await mountView()
    expect(host.querySelector('[data-testid="personal-profile-edit"]')).toBeTruthy()
    expect(host.textContent).toContain('编辑资料')
    expect(host.querySelector('.profile-form')).toBeNull()
    app.unmount()
    host.remove()
  })

  it('② 只提交改动字段；成功后强制刷新会话身份并让 /personal/info 失效重拉', async () => {
    const { host, app } = await mountView()
    clickText(host, '编辑资料')
    await settle()
    setInput(host, 'profileMobile', '13800138000')
    await settle()
    submitForm(host)
    await settle()
    expect(H.puts.length).toBe(1)
    expect(H.puts[0].path).toBe('/personal/update')
    expect(H.puts[0].body, '未改动的姓名/邮箱不得随请求发出').toEqual({ mobile: '13800138000' })
    expect(H.initCalls, '必须强制刷新会话身份').toEqual([true])
    expect(H.invalidated.length).toBe(1)
    expect(H.invalidated[0].queryKey).toEqual(['personal', 'info'])
    expect(host.textContent).toContain('资料已保存')
    expect(host.querySelector('.profile-form')).toBeNull()
    app.unmount()
    host.remove()
  })

  it('③ HTTP 200 + 信封 type:error 走失败分支：显示后端原文，不刷新不失效', async () => {
    H.updateResponse = { type: 'error', message: '手机号格式不正确' }
    const { host, app } = await mountView()
    clickText(host, '编辑资料')
    await settle()
    setInput(host, 'profileEmail', 'a@b.c')
    await settle()
    submitForm(host)
    await settle()
    expect(host.querySelector('.error-msg')?.textContent).toContain('手机号格式不正确')
    expect(host.textContent).not.toContain('资料已保存')
    expect(H.initCalls).toEqual([])
    expect(H.invalidated).toEqual([])
    expect(host.querySelector('.profile-form'), '失败时不得收起表单').toBeTruthy()
    app.unmount()
    host.remove()
  })

  it('④ 后端拒绝（404/401）显示真实原因；无改动不发请求', async () => {
    H.putError = '账号不存在或已被锁定'
    const { host, app } = await mountView()
    clickText(host, '编辑资料')
    await settle()
    submitForm(host)
    await settle()
    expect(H.puts.length, '无改动不得发请求').toBe(0)
    expect(host.querySelector('.error-msg')?.textContent).toContain('没有改动需要保存')
    setInput(host, 'profileName', 'admin2')
    await settle()
    submitForm(host)
    await settle()
    expect(H.puts.length).toBe(1)
    expect(host.querySelector('.error-msg')?.textContent).toContain('账号不存在或已被锁定')
    app.unmount()
    host.remove()
  })

})
