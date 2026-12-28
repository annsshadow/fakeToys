// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Personal 业务视图契约（t720 行为化改写）。
 *
 * 原契约分两块：
 *   ① 5 条 readFileSync + toContain/toMatch 的模板文本断言；
 *   ② R328 用 new Function 从源码抠 onSuccess/queryFn body 执行（仍依赖精确源码文本/花括号配对/锚点）。
 * 本版改为 jsdom 真挂载 Personal.vue + mock api/vue-query/useSession/toast，用真实交互断言 DOM 语义与请求：
 *   - 五个业务区块/头像上传/密码表单/授权 tab 与列表 → 真挂载 DOM 断言；
 *   - 副标题不暴露 API 路径、无端点调试按钮 → DOM 文本断言；
 *   - R328 D1：错误信封不弹成功、显示后端 message、不清空表单；成功路径清空表单；
 *   - R328 D2：双层信封 signatures[0].value 解包到 textarea、空列表回空串、写读端点链、响应式同步。
 *
 * 可证伪性由外部注入证明承担（note 115）：本文件无内置 mutate 反证元测试。
 * 不可行为化的源码断言：18 个已删除端点调试 handler 的「函数定义不存在」否定守卫——
 * 行为层无法区分「函数存在但未调用」与「函数不存在」，保留 1 条文本断言并注明理由。
 */
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  gets: [] as string[],
  posts: [] as Array<{ path: string; body: unknown }>,
  puts: [] as Array<{ path: string; body: unknown }>,
  sigValue: 'R328_SAVED_VALUE' as string | null,
  sigEmpty: false,
  sigDeferred: false,
  resolveSig: null as null | ((v?: unknown) => void),
  putResp: null as unknown,
  toasts: { success: [] as string[], error: [] as string[] },
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.gets.push(path)
      if (path === '/personal/info') return Promise.resolve({ type: 'success', data: { name: 'admin', mobile: '', email: '' } })
      if (path === '/person/signature/list') {
        const value = H.sigEmpty ? '' : H.sigValue
        const resp = { type: 'success', data: { signatures: value ? [{ id: 'x', name: 'SIGNATURE_x', value }] : [] } }
        if (H.sigDeferred) return new Promise((resolve) => { H.resolveSig = (v) => resolve(v ?? resp) })
        return Promise.resolve(resp)
      }
      if (path === '/person/empower/list/currentperson') {
        return Promise.resolve({ type: 'success', data: [{ id: 'e1', toName: '张三', enabled: true }], count: 1 })
      }
      if (path === '/person/empower/list/to') return Promise.resolve({ type: 'success', data: [], count: 0 })
      return Promise.resolve({ type: 'success', data: [] })
    },
    put: (path: string, body: unknown) => {
      H.puts.push({ path, body })
      if (H.putResp !== null) return Promise.resolve(H.putResp)
      return Promise.resolve({ type: 'success', data: {} })
    },
    post: (path: string, body: unknown) => {
      H.posts.push({ path, body })
      return Promise.resolve({ type: 'success', data: {} })
    },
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
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (m: string) => H.toasts.success.push(m),
    error: (m: string) => H.toasts.error.push(m),
  },
}))
vi.mock('../utils/localPrompt', () => ({ LocalPromptHost: { name: 'LocalPromptHost', template: '<div />' } }))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({
    state: { user: { name: 'admin', unique: 'u-t720', mobile: '', email: '' } },
    init: () => Promise.resolve(),
  }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref<any>(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    void Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e } finally { isLoading.value = false }
    })
    return { data, error, isLoading, refetch: () => {} }
  },
  useMutation: (opts: any) => ({
    mutate: (data: unknown, callbacks?: any) => {
      void Promise.resolve()
        .then(() => opts.mutationFn?.(data))
        .then((resp) => {
          opts.onSuccess?.(resp)
          callbacks?.onSuccess?.(resp)
        })
        .catch((err) => {
          opts.onError?.(err)
          callbacks?.onError?.(err)
        })
        .finally(() => callbacks?.onSettled?.())
    },
  }),
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

async function settle(rounds = 200): Promise<void> {
  for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() }
}

async function mountPersonal(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp>; dispose: () => void }> {
  const { default: View } = await import('./Personal.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await settle()
  return { host, app, dispose: () => app.unmount() }
}

function setPwd(host: HTMLElement, id: string, value: string): void {
  const el = host.querySelector('#' + id) as HTMLInputElement
  if (!el) throw new Error('未找到密码框: ' + id)
  el.value = value
  el.dispatchEvent(new Event('input', { bubbles: true }))
}

function submitPwd(host: HTMLElement): void {
  const form = host.querySelector('.pwd-form') as HTMLFormElement
  if (!form) throw new Error('未找到修改密码表单')
  form.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
}

function submitSignature(host: HTMLElement): void {
  const form = host.querySelector('[data-testid="personal-signature"] form') as HTMLFormElement
  if (!form) throw new Error('未找到签名表单')
  form.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
}

function resetH(): void {
  H.gets.length = 0
  H.posts.length = 0
  H.puts.length = 0
  H.sigValue = 'R328_SAVED_VALUE'
  H.sigEmpty = false
  H.sigDeferred = false
  H.resolveSig = null
  H.putResp = null
  H.toasts.success.length = 0
  H.toasts.error.length = 0
}

beforeEach(resetH)
afterEach(() => { document.body.innerHTML = '' })

describe('Personal 业务视图契约（行为断言）', () => {
  it('默认视图提供五个业务区块与 data-testid（真挂载 DOM）', async () => {
    const { host, app, dispose } = await mountPersonal()
    for (const id of ['personal-profile', 'personal-password', 'personal-signature', 'personal-security', 'personal-empower']) {
      expect(host.querySelector(`[data-testid="${id}"]`), `缺少业务区块 ${id}`).not.toBeNull()
    }
    const text = host.textContent ?? ''
    for (const title of ['个人中心', '我的资料', '修改密码', '个人签名', '账户安全与绑定', '授权委托']) {
      expect(text, `缺少区块标题 ${title}`).toContain(title)
    }
    dispose()
  })

  it('我的资料区有头像上传与信息列表控件（真挂载 DOM）', async () => {
    const { host, app, dispose } = await mountPersonal()
    expect(host.querySelector('[data-testid="personal-profile"] input[type="file"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="personal-avatar"]')).not.toBeNull()
    expect(host.querySelector('ul.profile-info')).not.toBeNull()
    expect(host.querySelectorAll('ul.profile-info .info-row').length).toBe(4)
    dispose()
  })

  it('修改密码区是带提交按钮的密码表单（真挂载 DOM）', async () => {
    const { host, app, dispose } = await mountPersonal()
    const form = host.querySelector('[data-testid="personal-password"] .pwd-form')
    expect(form?.tagName).toBe('FORM')
    expect(form?.querySelector('button[type="submit"]')).not.toBeNull()
    expect(form?.querySelectorAll('input[type="password"]').length).toBe(3)
    dispose()
  })

  it('授权委托区有范围切换 tab 与记录列表（真挂载 DOM）', async () => {
    const { host, app, dispose } = await mountPersonal()
    const tabs = host.querySelectorAll('[data-testid="personal-empower"] [role="tab"]')
    expect(tabs.length).toBe(2)
    expect(tabs[0].textContent).toContain('我发出的')
    expect(tabs[1].textContent).toContain('授权给我')
    // mock 返回一条「我发出的」记录 → emp-list 渲染
    const list = host.querySelector('[data-testid="personal-empower"] ul.emp-list')
    expect(list).not.toBeNull()
    expect((list?.textContent ?? '')).toContain('张三')
    dispose()
  })

  it('默认视图不暴露 API 路径、无端点调试按钮（DOM 文本）', async () => {
    const { host, app, dispose } = await mountPersonal()
    const subtitle = host.querySelector('.subtitle')?.textContent ?? ''
    expect(subtitle).not.toContain('/api/')
    expect(host.textContent).not.toContain('端点调试')
    dispose()
  })

  it('不可行为化守卫：端点调试 handler 函数定义已删除（源码否定守卫，保留文本断言）', async () => {
    const { readFileSync } = await import('node:fs')
    const { resolve } = await import('node:path')
    const src = readFileSync(resolve(import.meta.dirname, 'Personal.vue'), 'utf8')
    // 行为层无法区分「函数存在但未调用」与「函数不存在」——删掉函数后 DOM 无任何差异。
    // 这是删除后的源码级否定守卫，无法行为化；保留最小文本断言防止调试端点回退。
    for (const handler of [
      'uploadSignatureImage', 'loadSignatureManagers', 'loadAuthMeta', 'loadOauthConfig',
      'loadAuthOAuthServer', 'loadAuthShortDiag', 'loadMailMeta', 'loadAuthScopes',
      'loadAuthDetails', 'loadPersonalExtras', 'loadPersonalMore', 'loadPersonalRegistEmpower',
      'loadPersonalTwin', 'loadPersonalTwin2', 'acctSec', 'empManage', 'personMore', 'personExtra',
    ]) {
      expect(src, '端点调试 handler 应已删除: ' + handler).not.toContain('function ' + handler + '(')
    }
  })
})

describe('Personal R328 D1/D2 修复契约（行为断言）', () => {
  it('D1 错误信封不弹成功提示、显示后端 message、不清空表单（两处 onSuccess 均须检查）', async () => {
    H.putResp = { type: 'error', message: 'old password mismatch' }
    const { host, app, dispose } = await mountPersonal()
    setPwd(host, 'oldPwd', 'old123')
    setPwd(host, 'newPwd', 'new456')
    setPwd(host, 'confirmPwd', 'new456')
    submitPwd(host)
    await settle()
    expect(H.puts).toContainEqual({ path: '/person/password', body: { oldPassword: 'old123', newPassword: 'new456' } })
    expect(H.toasts.success, '错误信封绝不能弹密码修改成功').toEqual([])
    expect((host.querySelector('.pwd-form .error-msg')?.textContent ?? '')).toContain('old password mismatch')
    // 表单未清空：旧密码框仍是提交前的值（任一处 onSuccess 漏检都会清空 → 红）
    expect((host.querySelector('#oldPwd') as HTMLInputElement).value).toBe('old123')
    dispose()
  })

  it('D1 已知规则错误中文化、成功路径弹成功提示并清空表单', async () => {
    H.putResp = { type: 'error', message: 'password length must be between 6 and 64' }
    const { host, app, dispose } = await mountPersonal()
    setPwd(host, 'oldPwd', 'old123'); setPwd(host, 'newPwd', 'new456'); setPwd(host, 'confirmPwd', 'new456')
    submitPwd(host); await settle()
    expect((host.querySelector('.pwd-form .error-msg')?.textContent ?? '')).toContain('新密码长度需为 6-64 位')

    H.putResp = { type: 'success', data: {} }
    H.toasts.success.length = 0
    submitPwd(host); await settle()
    expect(H.toasts.success).toContain('密码修改成功')
    expect((host.querySelector('#oldPwd') as HTMLInputElement).value).toBe('')
    expect(host.querySelector('.pwd-form .error-msg')).toBeNull()
    dispose()
  })

  it('D2 双层信封 signatures[0].value 真解包到 textarea', async () => {
    H.sigValue = 'R328_SAVED_VALUE'
    const { host, app, dispose } = await mountPersonal()
    const ta = host.querySelector('textarea') as HTMLTextAreaElement
    expect(ta.value).toBe('R328_SAVED_VALUE')
    dispose()
  })

  it('D2 空签名列表回空串且不抛错', async () => {
    H.sigEmpty = true
    const { host, app, dispose } = await mountPersonal()
    expect((host.querySelector('textarea') as HTMLTextAreaElement).value).toBe('')
    dispose()
  })

  it('D2 签名保存与列表端点写读链未回退（真请求断言）', async () => {
    const { host, app, dispose } = await mountPersonal()
    expect(H.gets).toContain('/person/signature/list')
    const ta = host.querySelector('textarea') as HTMLTextAreaElement
    ta.value = '我的新签名'
    ta.dispatchEvent(new Event('input', { bubbles: true }))
    submitSignature(host)
    await settle()
    expect(H.posts).toContainEqual({ path: '/person/signature/save', body: { signature: '我的新签名', mimeType: 'image/png' } })
    expect(H.toasts.success).toContain('签名已保存')
    dispose()
  })

  it('D2 签名数据异步返回后响应式同步到 textarea（禁止 setup 期一次性快照）', async () => {
    H.sigDeferred = true
    const { host, app, dispose } = await mountPersonal()
    // query 尚未 resolve → textarea 空
    expect((host.querySelector('textarea') as HTMLTextAreaElement).value).toBe('')
    H.resolveSig?.({ type: 'success', data: { signatures: [{ value: 'LATE_VALUE' }] } })
    await settle()
    // watch(sigData) 响应式同步 → textarea 更新；一次性快照会永远留空
    expect((host.querySelector('textarea') as HTMLTextAreaElement).value).toBe('LATE_VALUE')
    dispose()
  })
})
