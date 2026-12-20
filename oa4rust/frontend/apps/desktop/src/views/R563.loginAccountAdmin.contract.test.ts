// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R563：账号管理页必须读写登录账号（auth_person）：列表走 /person/list/-/next/100，
 * 锁定态只读服务端 locked，锁定/解锁/重置密码都 PUT /person/**，且重置密码要填新密码并校验。
 * 反证：数据源换回 /users/list、锁定态换回前端 Set、重置密码换回无参 GET，本契约必红。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  users: [] as Record<string, unknown>[],
  putResponse: { data: true, type: 'success', message: '' } as Record<string, unknown>,
  resetResponse: { data: true, type: 'success', message: '' } as Record<string, unknown>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/person/list/-/next/100') return Promise.resolve({ data: H.users })
      return Promise.resolve({ data: [] })
    },
    post: (path: string, body?: unknown) => { H.calls.push({ method: 'post', path, body }); return Promise.resolve({ data: [] }) },
    put: (path: string, body?: any) => {
      H.calls.push({ method: 'put', path, body })
      // 服务端真值：锁定/解锁写成功后列表里的 locked 随之变化，状态列与按钮文案只读它。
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
const FACADE = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const SRC = readFileSync(VIEW, 'utf8')
const FACADE_SRC = readFileSync(FACADE, 'utf8')

function isLockedBody(source: string): string {
  const m = /function isLocked\(row: Row\): boolean \{([^\n]*)\}/.exec(source)
  if (!m) throw new Error('缺少 isLocked 函数')
  return m[1]
}

const GUARDS: Array<{ id: string; run: (source: string) => string }> = [
  {
    id: '①数据源是登录账号列表',
    run: (source) => (source.includes('orgPersonService.listUsers()') ? '仍在调用 listUsers' : !source.includes('orgPersonService.listLoginAccounts()') ? '未调用 listLoginAccounts' : ''),
  },
  {
    id: '②锁定态读服务端真值',
    run: (source) => (source.includes('lockedKeys') ? '仍保留前端 lockedKeys' : source.includes('ref<Set<string>>') ? '仍有前端锁定集合' : !/row\.locked === true/.test(isLockedBody(source)) ? 'isLocked 未读 row.locked' : ''),
  },
  {
    id: '③写操作命中登录账号端点',
    run: (source) => (source.includes('resetPersonPassword') ? '仍调 resetPersonPassword' : !source.includes('orgPersonService.updateLoginAccount(') ? '未调 updateLoginAccount' : !source.includes('orgPersonService.setLoginAccountLocked(') ? '未调 setLoginAccountLocked' : !source.includes('orgPersonService.resetLoginAccountPassword(') ? '未调 resetLoginAccountPassword' : ''),
  },
  {
    id: '④门面端点与动词',
    run: () => (!/listLoginAccounts:\s*\(\)\s*=>\s*guardEnvelope\(api\.get\('\/person\/list\/-\/next\/100'\)\)/.test(FACADE_SRC)
      ? '列表端点不是 GET /person/list/-/next/100'
      : !/setLoginAccountLocked:[\s\S]{0,240}?api\.put\(`\/person\/\$\{encodeURIComponent\(flag\)\}`, \{ locked \}\)/.test(FACADE_SRC)
        ? '锁定未 PUT /person/{flag} {locked}'
        : !/resetLoginAccountPassword:[\s\S]{0,240}?api\.put\(`\/person\/\$\{encodeURIComponent\(flag\)\}\/password`, \{ password \}\)/.test(FACADE_SRC)
          ? '重置密码未 PUT /person/{flag}/password {password}'
          : ''),
  },
  {
    id: '⑤重置密码内联表单与校验',
    run: (source) => {
      const need = ['data-testid="am-reset"', 'id="am-reset-password"', 'id="am-reset-confirm"', '确认重置', '两次输入的密码不一致', '密码需 6-64 位且同时包含字母与数字', '密码已重置，可用新密码登录']
      const missing = need.find((n) => !source.includes(n))
      return missing ? '缺少 ' + missing : source.includes('后端置空') ? '仍有旧的无参重置文案' : ''
    },
  },
  {
    id: '⑥状态列显示服务端锁定态',
    run: (source) => (!source.includes('data-testid="am-status"') ? '缺状态列' : !source.includes("isLocked(row) ? '已锁定' : '启用'") ? '状态列未读 isLocked' : ''),
  },
]
function failuresOf(source: string): string[] {
  return GUARDS.map((g) => ({ id: g.id, reason: g.run(source) })).filter((g) => g.reason).map((g) => g.id + '：' + g.reason)
}
function passedCount(source: string): number { return GUARDS.filter((g) => !g.run(source)).length }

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
  H.users = [{ id: 'u-1', uniqueId: 'zhangsan', name: '张三', mobile: '13800000001', email: 'zhang@example.test', locked: true }]
  H.putResponse = { data: true, type: 'success', message: '' }
  H.resetResponse = { data: true, type: 'success', message: '' }
})

describe('R563 账号管理读写登录账号（auth_person）', () => {
  it('①基线：六条守卫全部通过', () => {
    expect(failuresOf(SRC)).toEqual([])
    expect(passedCount(SRC)).toBe(GUARDS.length)
  })

  it('②运行时：列表走 auth_person 端点，状态列读服务端 locked', async () => {
    const { host, app } = await mountView()
    expect(H.calls.some((c) => c.method === 'get' && c.path === '/person/list/-/next/100'), '未调登录账号列表端点').toBe(true)
    expect(host.querySelector('[data-testid="am-status"]')?.textContent ?? '', '状态列未显示已锁定').toContain(normSrc('已锁定'))
    app.unmount(); host.remove()
  })

  it('③运行时：解锁/编辑/重置密码全部 PUT /person/**', async () => {
    const { host, app } = await mountView()
    click(actionButton(host, '解锁'))
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1', body: { locked: false } })
    expect(host.querySelector('[data-testid="am-status"]')?.textContent ?? '', '解锁后状态列未刷新').toContain(normSrc('启用'))
    click(actionButton(host, '编辑'))
    await settle()
    setInput(host, '#am-edit-name', '张三丰')
    submitForm(host, '[data-testid="am-edit"]')
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1', body: { name: '张三丰', mobile: '13800000001', email: 'zhang@example.test' } })
    click(actionButton(host, '重置密码'))
    await settle()
    setInput(host, '#am-reset-password', 'Abc12345')
    setInput(host, '#am-reset-confirm', 'Abc12345')
    submitForm(host, '[data-testid="am-reset"]')
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1/password', body: { password: 'Abc12345' } })
    expect(host.textContent ?? '', '缺成功提示').toContain(normSrc('密码已重置，可用新密码登录'))
    expect(H.calls.some((c) => c.path.includes('/reset/password')), '仍在走旧的无参重置端点').toBe(false)
    app.unmount(); host.remove()
  })

  it('④运行时：两次不一致与弱密码都被拦下，不发请求', async () => {
    const { host, app } = await mountView()
    click(actionButton(host, '重置密码'))
    await settle()
    setInput(host, '#am-reset-password', 'Abc12345')
    setInput(host, '#am-reset-confirm', 'Abc99999')
    submitForm(host, '[data-testid="am-reset"]')
    await settle()
    expect(host.querySelector('.am-action[role="alert"]')?.textContent ?? '').toContain(normSrc('两次输入的密码不一致'))
    setInput(host, '#am-reset-password', 'abcdef')
    setInput(host, '#am-reset-confirm', 'abcdef')
    submitForm(host, '[data-testid="am-reset"]')
    await settle()
    expect(host.querySelector('.am-action[role="alert"]')?.textContent ?? '').toContain(normSrc('密码需 6-64 位且同时包含字母与数字'))
    expect(H.calls.some((c) => c.method === 'put' && c.path === '/person/u-1/password'), '非法密码也发了请求').toBe(false)
    app.unmount(); host.remove()
  })

  it('⑤反证：数据源换回 /users/list 时守卫①必红', () => {
    const mutated = SRC.replace('orgPersonService.listLoginAccounts()', 'orgPersonService.listUsers()')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['①数据源是登录账号列表：仍在调用 listUsers'])
    expect(passedCount(mutated)).toBe(GUARDS.length - 1)
  })

  it('⑥反证：锁定态换回前端 Set 时守卫②必红', () => {
    const mutated = SRC.replace('function isLocked(row: Row): boolean { return row.locked === true }', "const lockedKeys = ref<Set<string>>(new Set())\nfunction isLocked(row: Row): boolean { return lockedKeys.value.has(accountKey(row)) }")
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['②锁定态读服务端真值：仍保留前端 lockedKeys'])
    expect(passedCount(mutated)).toBe(GUARDS.length - 1)
  })

  it('⑦反证：重置密码换回无参端点时守卫③必红', () => {
    const mutated = SRC.replace('orgPersonService.resetLoginAccountPassword(key, resetPwd.value)', 'orgPersonService.resetPersonPassword(key)')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['③写操作命中登录账号端点：仍调 resetPersonPassword'])
    expect(passedCount(mutated)).toBe(GUARDS.length - 1)
  })
})
