// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R489 Personal 修改密码错误态无障碍语义契约（t723 行为化改写）。
 *
 * 原契约是纯源码文本断言（readFileSync + data-oa-field-error 正则）。
 * 本版改为 jsdom 真挂载 Personal.vue + 安装真实 installFormErrorA11y 增强器，
 * 触发真实校验错误后断言增强器介入的 DOM 语义：
 *   - 错误 div 补 role=alert + 稳定 id；
 *   - 三个密码框补 aria-invalid=true + aria-describedby 指向错误 id；
 *   - 错误解除后控件复位。
 * 去掉 Personal.vue 的 data-oa-field-error 标记，增强器不介入 → 核心用例变红。
 *
 * 可证伪性由外部注入证明承担（note 114）：本文件无内置 mutate 反证元测试。
 * 不可行为化的源码断言：仅 .error-msg 的 CSS 规则文本（jsdom 不解析 scoped CSS
 * 内容，且样式值不属于 DOM 语义），保留 1 条并注明理由。
 */
// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'
import { installFormErrorA11y } from '../utils/formErrorA11y'

const H = vi.hoisted(() => ({
  puts: [] as Array<{ path: string; body: unknown }>,
  putError: '',
  putDeferred: false,
  resolvePut: null as null | (() => void),
}))

// Personal.vue 的依赖 mock（沿用 R506.personalProfileEdit.contract.test.ts 的成熟 harness）
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path === '/personal/info') return Promise.resolve({ type: 'success', data: { name: 'admin', mobile: '', email: '' } })
      if (path === '/person/signature/list') return Promise.resolve({ type: 'success', data: { signatures: [] } })
      if (path.startsWith('/person/empower/list')) return Promise.resolve({ type: 'success', data: [], count: 0 })
      return Promise.resolve({ type: 'success', data: [] })
    },
    put: (path: string, body: unknown) => {
      H.puts.push({ path, body })
      if (H.putError) return Promise.reject(new Error(H.putError))
      if (H.putDeferred) return new Promise((resolve) => { H.resolvePut = () => resolve({ type: 'success', data: {} }) })
      return Promise.resolve({ type: 'success', data: {} })
    },
    post: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
  },
}))

vi.mock('../utils/toast', () => ({ toast: { success: () => {}, error: () => {} } }))
vi.mock('../utils/localPrompt', () => ({ LocalPromptHost: { name: 'LocalPromptHost', template: '<div />' } }))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({
    state: { user: { name: 'admin', unique: 'u-r489', mobile: '', email: '' } },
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
  // 真实全局增强器：监听 v-if 插入的 [data-oa-field-error] 并补齐无障碍语义。
  const dispose = installFormErrorA11y(host)
  await settle()
  return { host, app, dispose }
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

function errorDiv(host: HTMLElement): HTMLElement | null {
  return host.querySelector('.pwd-form .error-msg[data-oa-field-error]')
}

function pwdInputs(host: HTMLElement): HTMLInputElement[] {
  return ['oldPwd', 'newPwd', 'confirmPwd'].map((id) => host.querySelector('#' + id) as HTMLInputElement)
}

beforeEach(() => {
  H.puts.length = 0
  H.putError = ''
  H.putDeferred = false
  H.resolvePut = null
})
afterEach(() => { document.body.innerHTML = '' })

describe('Personal 修改密码错误态无障碍语义（行为断言）', () => {
  it('密码错误 div 纳入全局增强器：role=alert + 稳定 id + 三密码框 aria-invalid/aria-describedby（核心）', async () => {
    const { host, app, dispose } = await mountPersonal()
    // 空密码提交 → savePassword 设 pwdError='请填写完整密码'（纯前端，不调 api）
    submitPwd(host)
    await settle()

    const err = errorDiv(host)
    expect(err, 'pwdError 错误 div 应渲染').not.toBeNull()
    expect(err!.getAttribute('role')).toBe('alert')
    expect(err!.id).toMatch(/^oa-field-error-\d+$/)

    for (const input of pwdInputs(host)) {
      expect(input.getAttribute('aria-invalid')).toBe('true')
      expect((input.getAttribute('aria-describedby') ?? '').split(/\s+/).filter(Boolean)).toContain(err!.id)
    }
    expect(err!.textContent ?? '').toContain('请填写完整密码')
    dispose()
    app.unmount()
  })

  it('错误解除后增强器复位三密码框（aria-invalid/aria-describedby 移除）', async () => {
    const { host, app, dispose } = await mountPersonal()
    submitPwd(host)
    await settle()
    expect(pwdInputs(host)[0].getAttribute('aria-invalid')).toBe('true')

    // 两次密码不一致错误：填旧密码+不匹配的新密码+确认 → 仍错误（复位后再介入）
    setPwd(host, 'oldPwd', 'old123')
    setPwd(host, 'newPwd', 'new456')
    setPwd(host, 'confirmPwd', 'different')
    submitPwd(host)
    await settle()
    expect(errorDiv(host)!.textContent ?? '').toContain('两次密码不一致')

    // 成功路径：合法密码 + 一致 → api.put 成功 → onSuccess 清空 pwdError
    setPwd(host, 'newPwd', 'new456')
    setPwd(host, 'confirmPwd', 'new456')
    submitPwd(host)
    await settle()
    expect(H.puts).toContainEqual({ path: '/person/password', body: { oldPassword: 'old123', newPassword: 'new456' } })
    expect(errorDiv(host)).toBeNull()
    for (const input of pwdInputs(host)) {
      expect(input.hasAttribute('aria-invalid')).toBe(false)
      expect(input.hasAttribute('aria-describedby')).toBe(false)
    }
    dispose()
    app.unmount()
  })

  it('三密码框保留 autocomplete/v-model/data-testid 语义（业务零改）', async () => {
    const { host, app, dispose } = await mountPersonal()
    const [oldPwd, newPwd, confirmPwd] = pwdInputs(host)
    expect(oldPwd.getAttribute('autocomplete')).toBe('current-password')
    expect(newPwd.getAttribute('autocomplete')).toBe('new-password')
    expect(confirmPwd.getAttribute('autocomplete')).toBe('new-password')
    expect(host.querySelector('[data-testid="personal-password"]')).not.toBeNull()
    // v-model 绑定真值：填值后再次提交的错误文本反映的是填入值对应的校验分支
    setPwd(host, 'oldPwd', 'old123')
    setPwd(host, 'newPwd', 'new456')
    submitPwd(host) // confirm 为空 → 两次不一致
    await settle()
    expect(errorDiv(host)!.textContent ?? '').toContain('两次密码不一致')
    expect(oldPwd.value).toBe('old123')
    expect(newPwd.value).toBe('new456')
    dispose()
    app.unmount()
  })

  it('保存按钮在提交中 disabled（业务零改：pwdSaving 绑定）', async () => {
    H.putDeferred = true
    const { host, app, dispose } = await mountPersonal()
    setPwd(host, 'oldPwd', 'old123')
    setPwd(host, 'newPwd', 'new456')
    setPwd(host, 'confirmPwd', 'new456')
    submitPwd(host)
    await settle()
    const saveBtn = host.querySelector('.pwd-form button[type="submit"]') as HTMLButtonElement
    expect(saveBtn).toBeTruthy()
    expect((saveBtn.textContent ?? '').trim()).toBe('保存中...')
    expect(saveBtn.disabled).toBe(true)
    H.resolvePut?.()
    await settle()
    expect(saveBtn.disabled).toBe(false)
    dispose()
    app.unmount()
  })

  it('不可行为化守卫：错误态样式类名为 error-msg（scoped CSS 不入 DOM 语义，保留文本断言）', async () => {
    const { readFileSync } = await import('node:fs')
    const { resolve } = await import('node:path')
    const src = readFileSync(resolve(import.meta.dirname, 'Personal.vue'), 'utf8')
    // jsdom 不解析 <style scoped> 内容、样式值不是 DOM 语义，无法行为化；
    // 仅保留这一条最小文本断言，防止 error-msg 视觉样式被误删。
    expect(src).toContain('.error-msg{color:var(--color-error);font-size:13px;padding:8px 0}')
  })
})
