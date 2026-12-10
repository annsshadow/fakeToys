// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t3 账号管理行操作契约：编辑 / 锁定 / 解锁 / 重置密码必须真调 organization/assemble/control/** 路由，
 * 后端 error 信封必须显示为可见提示。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  users: [] as Record<string, unknown>[],
  putResponse: { data: true, type: 'success', message: '' } as Record<string, unknown>,
  lockResponse: { data: true, type: 'success', message: '' } as Record<string, unknown>,
  unlockResponse: { data: true, type: 'success', message: '' } as Record<string, unknown>,
  resetResponse: { data: true, type: 'success', message: '' } as Record<string, unknown>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/person/list/id/next/100') return Promise.resolve({ data: H.users })
      if (path.endsWith('/person/u-1/password')) return Promise.resolve(H.resetResponse)
      return Promise.resolve({ data: [] })
    },
    post: (path: string, body?: unknown) => { H.calls.push({ method: 'post', path, body }); return Promise.resolve(path.includes('/lock/') ? H.lockResponse : { data: [] }) },
    put: (path: string, body?: any) => {
      H.calls.push({ method: 'put', path, body })
      // 服务端真值：锁定/解锁写成功后列表里的 locked 随之变化，视图的状态列与按钮文案只读它。
      if (body && typeof body === 'object' && 'locked' in body) H.users = H.users.map((u) => ({ ...u, locked: body.locked }))
      return Promise.resolve(path.endsWith('/password') ? H.resetResponse : H.putResponse)
    },
    delete: (path: string) => { H.calls.push({ method: 'delete', path, body: undefined }); return Promise.resolve({ data: [] }) },
  },
  ApiError: class ApiError extends Error { status: number; payload?: unknown; constructor(message: string, status = 0, payload?: unknown) { super(message); this.name = 'ApiError'; this.status = status; this.payload = payload } },
  extractErrorMessage: (response: unknown) => String((response as { message?: unknown } | null)?.message ?? ''),
  useSession: () => ({ state: { value: { user: null } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    const run = async () => { try { data.value = await opts.queryFn() } catch (e) { error.value = e } finally { isLoading.value = false } }
    Promise.resolve().then(run)
    return { data, error, isLoading, refetch: () => { isLoading.value = true; return run() } }
  },
}))

const VIEW = resolve(import.meta.dirname, './AccountManagementView.vue')
function viewSrc(): string { return readFileSync(VIEW, 'utf8') }

async function mountView() {
  const { default: View } = await import('./AccountManagementView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return { host, app }
}
async function settle(rounds = 100): Promise<void> { for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() } }
function click(node: Element | null): void { (node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })) }
function actionButton(host: HTMLElement, label: string): Element | null {
  return [...host.querySelectorAll('.am-list .o2-cell-actions button')].find((b) => (b.textContent ?? '').trim() === label) ?? null
}
function setInput(host: HTMLElement, selector: string, value: string): void { const el = host.querySelector(selector) as HTMLInputElement; el.value = value; el.dispatchEvent(new Event('input', { bubbles: true })) }
function submitForm(host: HTMLElement, selector: string): void { (host.querySelector(selector) as HTMLFormElement).dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })) }

beforeEach(() => {
  H.calls.length = 0
  H.users = [{ id: 'u-1', name: '张三', mobile: '13800000001', email: 'zhang@example.test', unitId: 'd-1' }]
  H.putResponse = { data: true, type: 'success', message: '' }
  H.lockResponse = { data: true, type: 'success', message: '' }
  H.unlockResponse = { data: true, type: 'success', message: '' }
  H.resetResponse = { data: true, type: 'success', message: '' }
})

describe('t3 账号管理行操作', () => {
  it('①行操作入口齐备', () => {
    const s = viewSrc()
    for (const label of ['编辑', '锁定', '解锁', '重置密码']) expect(s).toContain(label)
  })

  it('②编辑：PUT /person/u-1 携带表单字段', async () => {
    const { host, app } = await mountView()
    click(actionButton(host, '编辑'))
    await settle()
    expect((host.querySelector('#am-edit-name') as HTMLInputElement).value).toBe('张三')
    setInput(host, '#am-edit-name', '张三丰')
    submitForm(host, '[data-testid="am-edit"]')
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1', body: { name: '张三丰', mobile: '13800000001', email: 'zhang@example.test' } })
    app.unmount(); host.remove()
  })

  it('③锁定→解锁→重置密码：三次真实写调用', async () => {
    const { host, app } = await mountView()
    click(actionButton(host, '锁定'))
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1', body: { locked: true } })
    click(actionButton(host, '解锁'))
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1', body: { locked: false } })
    click(actionButton(host, '重置密码'))
    await settle()
    setInput(host, '#am-reset-password', 'Abc12345')
    setInput(host, '#am-reset-confirm', 'Abc12345')
    submitForm(host, '[data-testid="am-reset"]')
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1/password', body: { password: 'Abc12345' } })
    app.unmount(); host.remove()
  })

  it('④后端 error 信封显示为可见错误提示', async () => {
    H.putResponse = { data: null, type: 'error', message: 'person not found' }
    const { host, app } = await mountView()
    click(actionButton(host, '编辑'))
    await settle()
    submitForm(host, '[data-testid="am-edit"]')
    await settle()
    expect(host.querySelector('.am-action[role="alert"]')?.textContent).toContain('person not found')
    app.unmount(); host.remove()
  })
})
