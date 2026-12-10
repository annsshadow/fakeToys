// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R575（t192）通讯录人员抽屉「锁定/解锁」「重置密码」必须作用于登录账号（auth_person）：
 *  - 已关联（personDetail.person 非空）：先写登录域 setLoginAccountLocked，成功后才同步组织名册；
 *  - 未关联：不调登录域，只写组织名册，并如实提示无法限制登录；
 *  - 锁定显示态来自 getLoginAccount 的 locked 真值，不再用 x_org_person.status 冒充；
 *  - 重置密码为内联双输入，走 PUT /person/{flag}/password，未关联时按钮禁用。
 * 正向 10 条 + 变异反证 4 条（均断言真实失败输出）。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createApp, h, nextTick, ref, unref, watch } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  depts: [] as Record<string, unknown>[],
  people: [] as Record<string, unknown>[],
  detailPerson: 'u-1',
  loginAccount: { id: 'u-1', locked: false } as Record<string, unknown>,
  failLoginPut: false,
  writeResponse: { data: true, type: 'success', message: '' } as Record<string, unknown>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/departments/tree') return Promise.resolve({ data: { data: H.depts }, type: 'success', message: '' })
      if (path === '/person/u-1') return Promise.resolve({ data: H.loginAccount })
      return Promise.resolve(H.writeResponse)
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      if (path === '/organization/assemble/control/person/list/filter/1/size/20') {
        return Promise.resolve({ data: { count: H.people.length, page: 1, size: 20, data: H.people }, type: 'success', message: '' })
      }
      if (path.startsWith('/person/detail/')) return Promise.resolve({ data: { name: '张工', person: H.detailPerson }, type: 'success', message: '' })
      return Promise.resolve(H.writeResponse)
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ method: 'put', path, body })
      if (H.failLoginPut && path === '/person/u-1') return Promise.reject(new Error('登录域写入失败'))
      return Promise.resolve(H.writeResponse)
    },
    delete: (path: string) => { H.calls.push({ method: 'delete', path, body: undefined }); return Promise.resolve(H.writeResponse) },
  },
  ApiError: class ApiError extends Error {
    status: number
    constructor(message: string, status = 0) { super(message); this.name = 'ApiError'; this.status = status }
  },
  extractErrorMessage: (response: unknown) => String((response as { message?: unknown } | null)?.message ?? ''),
  useSession: () => ({ state: { value: { user: null } } }),
}))

vi.mock('vue-router', () => ({ useRoute: () => ({ params: {}, query: {} }) }))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    const enabledOf = () => opts.enabled === undefined ? true : (typeof opts.enabled === 'function' ? opts.enabled() : !!unref(opts.enabled))
    const keyOf = () => JSON.stringify(unref(opts.queryKey))
    const run = () => {
      if (!enabledOf()) return
      Promise.resolve(opts.queryFn?.())
        .then((v: unknown) => { data.value = v; error.value = null; isError.value = false })
        .catch((e: unknown) => { error.value = e; isError.value = true })
    }
    run()
    watch([() => enabledOf(), keyOf], () => run())
    return { data, error, isLoading, isError, refetch: () => { run(); return Promise.resolve() } }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const VIEW = resolve(import.meta.dirname, './OrgDirectoryView.vue')
const FACADE = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const SRC = readFileSync(VIEW, 'utf8')

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./OrgDirectoryView.vue')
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
function setInput(host: HTMLElement, selector: string, value: string): void {
  const el = host.querySelector(selector) as HTMLInputElement
  el.value = value
  el.dispatchEvent(new Event('input', { bubbles: true }))
}
function submitForm(host: HTMLElement, selector: string): void {
  (host.querySelector(selector) as HTMLFormElement).dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
}
async function openDrawer(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const mounted = await mountView()
  click(mounted.host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
  await settle()
  click(mounted.host.querySelector('[data-testid="org-person-list"] .person-link'))
  await settle()
  return mounted
}

/** 取 src 里某个 async function 的完整函数体（花括号配平，支持嵌套块）。 */
function fnBlock(src: string, name: string): string {
  const start = src.indexOf('async function ' + name)
  if (start < 0) throw new Error('缺少函数 ' + name)
  let depth = 0
  let seen = false
  for (let i = start; i < src.length; i++) {
    if (src[i] === '{') { depth++; seen = true } else if (src[i] === '}') { depth--; if (seen && depth === 0) return src.slice(start, i + 1) }
  }
  throw new Error('函数未闭合 ' + name)
}
/** 拆出 togglePersonLock 的「已关联」与「未关联」两个顶层分支。 */
function branches(src: string): { linked: string; unlinked: string } | null {
  const t = fnBlock(src, 'togglePersonLock')
  const start = t.indexOf('if (person) {')
  const elseAt = start < 0 ? -1 : t.indexOf('\n    } else {', start)
  if (start < 0 || elseAt < 0) return null
  return { linked: t.slice(start, elseAt), unlinked: t.slice(elseAt) }
}

function gLockLinked(src: string): void {
  const b = branches(src)
  if (!b) return
  const loginAt = b.linked.indexOf('setLoginAccountLocked(person, targetLocked)')
  if (loginAt < 0) throw new Error('已关联分支未先写登录域')
  const lockAt = b.linked.indexOf('await orgPersonService.lockPerson(')
  const unlockAt = b.linked.indexOf('await orgPersonService.unlockPerson(')
  if (lockAt < 0 || unlockAt < 0) throw new Error('已关联分支未同步组织名册')
  if (loginAt > lockAt || loginAt > unlockAt) throw new Error('组织名册先于登录域写入')
  if (!b.linked.includes('已锁定登录账号与组织名册') || !b.linked.includes('已解锁登录账号与组织名册')) throw new Error('已关联分支成功文案未说明双写')
}

function gPersonGuard(src: string): void {
  const t = fnBlock(src, 'togglePersonLock')
  if (!t.includes('if (person) {')) throw new Error('未关联人员仍调登录域：缺少 person 守卫')
  const b = branches(src)
  if (!b) return
  if (b.unlinked.includes('setLoginAccountLocked') || b.unlinked.includes('getLoginAccount')) throw new Error('未关联人员仍调登录域')
  if (!b.unlinked.includes('lockPerson(') || !b.unlinked.includes('unlockPerson(')) throw new Error('未关联分支未写组织名册')
  if (!b.unlinked.includes('该人员未关联登录账号，仅更新组织名册状态；无法限制登录')) throw new Error('未关联分支提示不诚实')
}

function gLockDisplay(src: string): void {
  if (!src.includes('const loginLocked = computed(() => loginAccount.value?.locked === true)')) throw new Error('锁定态未读登录域 locked 真值')
  if (!src.includes('const selectedPersonLocked = computed(() => (loginLinked.value ? loginLocked.value : orgPersonLocked.value))')) throw new Error('锁定显示仍以组织名册状态冒充登录态')
}

function gReset(src: string): void {
  if (src.includes('resetPersonPassword(')) throw new Error('重置密码仍走组织名册旧端点')
  if (!src.includes('orgPersonService.resetLoginAccountPassword(person, password)')) throw new Error('重置密码未走登录域')
  for (const id of ['org-person-reset-password', 'org-person-reset-confirm']) if (!src.includes('id="' + id + '"')) throw new Error('缺少重置密码输入框 ' + id)
  if (!src.includes(':disabled="!loginLinked"')) throw new Error('未关联人员重置按钮未禁用')
  if (!src.includes("'该人员未关联登录账号，无法重置登录密码'")) throw new Error('未关联人员重置按钮缺少 title 说明')
  if (!src.includes("'密码需 6-64 位且同时包含字母与数字'")) throw new Error('缺少密码强度校验文案')
  if (!src.includes("'两次输入的密码不一致'")) throw new Error('缺少两次密码一致性校验')
}

const GUARDS = [gLockLinked, gPersonGuard, gLockDisplay, gReset]
function failuresOf(src: string): string[] {
  const failures: string[] = []
  for (const guard of GUARDS) {
    try { guard(src) } catch (error) { failures.push(error instanceof Error ? error.message : String(error)) }
  }
  return failures
}

beforeEach(() => {
  H.calls.length = 0
  H.depts = [{ id: 'unit-7', name: '研发部' }]
  H.people = [{ id: 'p-1', name: '张工', mobile: '13800000000', email: 'zhang@example.test', unitId: 'unit-7', status: 'active' }]
  H.detailPerson = 'u-1'
  H.loginAccount = { id: 'u-1', locked: false }
  H.failLoginPut = false
  H.writeResponse = { data: true, type: 'success', message: '' }
})

describe('R575 通讯录人员抽屉写登录账号：正向', () => {
  it('①门面 getLoginAccount 命中 GET /person/{flag}', async () => {
    const { orgPersonService } = await import('../../../../packages/apis/src/domainFacades')
    H.calls.length = 0
    await orgPersonService.getLoginAccount('u-1')
    expect(H.calls).toEqual([{ method: 'get', path: '/person/u-1', body: undefined }])
  })

  it('②源码守卫基线：双写顺序、person 守卫、显示真值、重置表单全部成立', () => {
    expect(failuresOf(SRC)).toEqual([])
  })

  it('③已关联人员锁定：先 PUT 登录域，再 POST 组织名册，成功文案说明双写', async () => {
    const { host, app } = await openDrawer()
    expect(host.querySelector('[data-testid="org-person-login-state"]')?.textContent).toContain('未锁定')
    click(host.querySelector('[data-testid="org-person-lock-toggle"]'))
    await settle()
    const writes = H.calls.filter((c) => (c.method === 'put' && c.path === '/person/u-1') || (c.method === 'post' && c.path === '/organization/assemble/control/person/lock/p-1'))
    expect(writes.map((c) => c.method + ' ' + c.path)).toEqual(['put /person/u-1', 'post /organization/assemble/control/person/lock/p-1'])
    expect(writes[0]!.body).toEqual({ locked: true })
    expect(host.textContent ?? '').toContain('已锁定登录账号与组织名册')
    app.unmount(); host.remove()
  })

  it('④未关联人员锁定：不调登录域，只写组织名册，并如实提示无法限制登录', async () => {
    H.detailPerson = ''
    const { host, app } = await openDrawer()
    expect(host.querySelector('[data-testid="org-person-login-state"]')?.textContent).toContain('未关联登录账号')
    click(host.querySelector('[data-testid="org-person-lock-toggle"]'))
    await settle()
    expect(H.calls.some((c) => c.path === '/person/u-1')).toBe(false)
    expect(H.calls.some((c) => c.method === 'post' && c.path === '/organization/assemble/control/person/lock/p-1')).toBe(true)
    expect(host.textContent ?? '').toContain('该人员未关联登录账号，仅更新组织名册状态；无法限制登录')
    app.unmount(); host.remove()
  })

  it('⑤登录域写入失败：role=alert 显示真实错误，且不再写组织名册、不提示成功', async () => {
    H.failLoginPut = true
    const { host, app } = await openDrawer()
    click(host.querySelector('[data-testid="org-person-lock-toggle"]'))
    await settle()
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('登录域写入失败')
    expect(H.calls.some((c) => c.method === 'post' && c.path === '/organization/assemble/control/person/lock/p-1')).toBe(false)
    expect(host.textContent ?? '').not.toContain('已锁定登录账号与组织名册')
    app.unmount(); host.remove()
  })

  it('⑥锁定显示取登录域真值：组织名册 status=lock 但登录未锁定 → 显示「锁定」；未关联才显示组织名册「解锁」', async () => {
    H.people = [{ id: 'p-1', name: '张工', unitId: 'unit-7', status: 'lock' }]
    H.loginAccount = { id: 'u-1', locked: false }
    const first = await openDrawer()
    expect(first.host.querySelector('[data-testid="org-person-lock-toggle"]')?.textContent?.trim()).toBe('锁定')
    first.app.unmount(); first.host.remove()

    H.detailPerson = ''
    const second = await openDrawer()
    expect(second.host.querySelector('[data-testid="org-person-lock-toggle"]')?.textContent?.trim()).toBe('解锁')
    second.app.unmount(); second.host.remove()
  })

  it('⑦重置密码：不一致/弱密码就地报错且不发请求，合规后 PUT /person/{flag}/password', async () => {
    const { host, app } = await openDrawer()
    click(host.querySelector('[data-testid="org-person-reset-password"]'))
    await settle()
    expect(host.querySelector('[data-testid="org-person-reset"]')).not.toBeNull()
    setInput(host, '#org-person-reset-password', 'Abc12345')
    setInput(host, '#org-person-reset-confirm', 'Abc12346')
    submitForm(host, '[data-testid="org-person-reset"]')
    await settle()
    expect(host.textContent ?? '').toContain('两次输入的密码不一致')
    setInput(host, '#org-person-reset-password', 'abc')
    setInput(host, '#org-person-reset-confirm', 'abc')
    submitForm(host, '[data-testid="org-person-reset"]')
    await settle()
    expect(host.textContent ?? '').toContain('密码需 6-64 位且同时包含字母与数字')
    expect(H.calls.some((c) => c.method === 'put' && c.path === '/person/u-1/password')).toBe(false)
    setInput(host, '#org-person-reset-password', 'Abc12345')
    setInput(host, '#org-person-reset-confirm', 'Abc12345')
    submitForm(host, '[data-testid="org-person-reset"]')
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1/password', body: { password: 'Abc12345' } })
    expect(host.textContent ?? '').toContain('密码已重置，可用新密码登录')
    app.unmount(); host.remove()
  })

  it('⑧未关联人员：重置密码按钮 disabled 且带 title 说明', async () => {
    H.detailPerson = ''
    const { host, app } = await openDrawer()
    const button = host.querySelector('[data-testid="org-person-reset-password"]') as HTMLButtonElement
    expect(button.disabled).toBe(true)
    expect(button.getAttribute('title')).toBe('该人员未关联登录账号，无法重置登录密码')
    app.unmount(); host.remove()
  })
})

describe('R575 变异反证（基线 4 passed / 0 failed）', () => {
  it('⑨锁定只写登录域、不同步组织名册 → 判红', () => {
    expect(failuresOf(SRC)).toEqual([])
    const line = "        await orgPersonService.lockPerson(selectedPersonId.value, { desc: '管理员在通讯录锁定', lockExpiredTime: '' })\n"
    const mutated = SRC.replace(line, '')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['已关联分支未同步组织名册'])
  })

  it('⑩未关联人员也走进登录域（去掉 person 守卫）→ 判红', () => {
    expect(failuresOf(SRC)).toEqual([])
    const mutated = SRC.replace('if (person) {', 'if (true) {')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['未关联人员仍调登录域：缺少 person 守卫'])
  })

  it('⑪重置密码退回 GET /organization/.../reset/password → 判红', () => {
    expect(failuresOf(SRC)).toEqual([])
    const mutated = SRC.replace('await orgPersonService.resetLoginAccountPassword(person, password)', 'await orgPersonService.resetPersonPassword(person)')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['重置密码仍走组织名册旧端点'])
  })

  it('⑫锁定显示退回单一组织名册 status → 判红', () => {
    expect(failuresOf(SRC)).toEqual([])
    const mutated = SRC.replace('loginLocked.value : orgPersonLocked.value', 'orgPersonLocked.value')
    expect(mutated).not.toBe(SRC)
    expect(failuresOf(mutated)).toEqual(['锁定显示仍以组织名册状态冒充登录态'])
  })
})