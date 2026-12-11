// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t3 组织管理写操作契约（通讯录）：部门新增/重命名/删除与人员编辑/删除/锁定/解锁/重置密码
 * 必须真调 organization/assemble/control/** 已注册路由；后端 error 信封必须转成可见提示，不得伪造成功。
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
  loginAccount: { id: 'u-1', locked: false } as Record<string, unknown>,
  unitCreateResponse: { data: { id: 'unit-new', name: '新部门' }, type: 'success', message: '' } as Record<string, unknown>,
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
      if (path.startsWith('/person/detail/')) return Promise.resolve({ data: { name: '张工', email: 'zhang@example.test', person: 'u-1' }, type: 'success', message: '' })
      if (path === '/organization/assemble/control/unit') return Promise.resolve(H.unitCreateResponse)
      return Promise.resolve(H.writeResponse)
    },
    put: (path: string, body?: unknown) => { H.calls.push({ method: 'put', path, body }); return Promise.resolve(H.writeResponse) },
    delete: (path: string) => { H.calls.push({ method: 'delete', path, body: undefined }); return Promise.resolve(H.writeResponse) },
  },
  ApiError: class ApiError extends Error {
    status: number
    payload?: unknown
    constructor(message: string, status = 0, payload?: unknown) { super(message); this.name = 'ApiError'; this.status = status; this.payload = payload }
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
function viewSrc(): string { return readFileSync(VIEW, 'utf8') }

async function mountView() {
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

beforeEach(() => {
  H.calls.length = 0
  H.depts = [{ id: 'unit-7', name: '研发部' }]
  H.people = [{ id: 'p-1', name: '张工', mobile: '13800000000', email: 'zhang@example.test', unitId: 'unit-7', status: 'active' }]
  H.unitCreateResponse = { data: { id: 'unit-new', name: '新部门' }, type: 'success', message: '' }
  H.writeResponse = { data: true, type: 'success', message: '' }
  H.loginAccount = { id: 'u-1', locked: false }
})

describe('t3 通讯录组织写操作', () => {
  it('①部门与人员写入口齐备，且视图不直连 api 字面端点', () => {
    const s = viewSrc()
    for (const id of ['org-dept-create-toggle', 'org-dept-rename-toggle', 'org-dept-delete-toggle', 'org-person-edit-toggle', 'org-person-lock-toggle', 'org-person-reset-password', 'org-person-delete-toggle']) {
      expect(s, '缺写入口 ' + id).toContain('data-testid="' + id + '"')
    }
    expect(s).not.toMatch(/api\.(get|post|put|delete)\(/)
  })

  it('②门面写方法命中 organization/assemble/control/** 已注册路由与动词', async () => {
    const { orgPersonService } = await import('../../../../packages/apis/src/domainFacades')
    H.calls.length = 0
    await orgPersonService.createUnit({ name: '研发部', parentId: 'unit-7' })
    await orgPersonService.updateUnit('unit-7', { name: '研发中心' })
    await orgPersonService.deleteUnit('unit-7')
    await orgPersonService.updatePerson('p-1', { name: '张三' })
    await orgPersonService.deletePerson('p-1')
    await orgPersonService.setLoginAccountLocked('u-1', true)
    await orgPersonService.setLoginAccountLocked('u-1', false)
    await orgPersonService.resetLoginAccountPassword('u-1', 'Abc12345')
    expect(H.calls).toEqual([
      { method: 'post', path: '/organization/assemble/control/unit', body: { name: '研发部', parentId: 'unit-7' } },
      { method: 'put', path: '/organization/assemble/control/unit/unit-7', body: { name: '研发中心' } },
      { method: 'delete', path: '/organization/assemble/control/unit/unit-7', body: undefined },
      { method: 'put', path: '/organization/assemble/control/person/p-1', body: { name: '张三' } },
      { method: 'delete', path: '/organization/assemble/control/person/p-1', body: undefined },
      { method: 'put', path: '/person/u-1', body: { locked: true } },
      { method: 'put', path: '/person/u-1', body: { locked: false } },
      { method: 'put', path: '/person/u-1/password', body: { password: 'Abc12345' } },
    ])
  })

  it('③选中部门后新增子部门：POST /unit 携带 parentId，成功后刷新树', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle()
    click(host.querySelector('[data-testid="org-dept-create-toggle"]'))
    await settle()
    expect(host.querySelector('[data-testid="org-dept-parent-hint"]')?.textContent).toContain('unit-7')
    setInput(host, '#org-dept-name', '子部门')
    submitForm(host, '[data-testid="org-dept-form"]')
    await settle()
    const writes = H.calls.filter((c) => c.method === 'post' && c.path === '/organization/assemble/control/unit')
    expect(writes.length).toBe(1)
    expect(writes[0]!.body).toEqual({ name: '子部门', parentId: 'unit-7' })
    expect(H.calls.filter((c) => c.method === 'get' && c.path === '/departments/tree').length).toBeGreaterThan(1)
    app.unmount(); host.remove()
  })

  it('④未选部门时新增为顶级部门（parentId 空串）', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-create-toggle"]'))
    await settle()
    expect(host.querySelector('[data-testid="org-dept-parent-hint"]')?.textContent).toContain('顶级')
    setInput(host, '#org-dept-name', '顶级新部门')
    submitForm(host, '[data-testid="org-dept-form"]')
    await settle()
    const writes = H.calls.filter((c) => c.method === 'post' && c.path === '/organization/assemble/control/unit')
    expect(writes.length).toBe(1)
    expect(writes[0]!.body).toEqual({ name: '顶级新部门', parentId: '' })
    app.unmount(); host.remove()
  })

  it('⑤后端 error 信封显示为可见错误提示', async () => {
    H.unitCreateResponse = { data: null, type: 'error', message: 'unit already exists' }
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-create-toggle"]'))
    await settle()
    setInput(host, '#org-dept-name', '重复部门')
    submitForm(host, '[data-testid="org-dept-form"]')
    await settle()
    expect(host.querySelector('[role="alert"]')?.textContent).toContain('unit already exists')
    app.unmount(); host.remove()
  })

  it('⑥人员抽屉：编辑 PUT、锁定 POST、重置密码 GET、删除 DELETE 全部真调后端', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle()
    click(host.querySelector('[data-testid="org-person-list"] .person-link'))
    await settle()

    click(host.querySelector('[data-testid="org-person-edit-toggle"]'))
    await settle()
    setInput(host, '#org-person-edit-name', '张工改')
    submitForm(host, '[data-testid="org-person-edit"]')
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/organization/assemble/control/person/p-1', body: { name: '张工改', mobile: '13800000000', email: 'zhang@example.test' } })

    click(host.querySelector('[data-testid="org-person-lock-toggle"]'))
    await settle()
    expect(H.calls.filter((c) => (c.method === 'put' && c.path === '/person/u-1') || (c.method === 'post' && c.path === '/organization/assemble/control/person/lock/p-1')).map((c) => c.method + ' ' + c.path)).toEqual(['put /person/u-1', 'post /organization/assemble/control/person/lock/p-1'])

    click(host.querySelector('[data-testid="org-person-reset-password"]'))
    await settle()
    setInput(host, '#org-person-reset-password', 'Abc12345')
    setInput(host, '#org-person-reset-confirm', 'Abc12345')
    submitForm(host, '[data-testid="org-person-reset"]')
    await settle()
    expect(H.calls).toContainEqual({ method: 'put', path: '/person/u-1/password', body: { password: 'Abc12345' } })

    click(host.querySelector('[data-testid="org-person-delete-toggle"]'))
    await settle()
    click(host.querySelector('[data-testid="org-person-delete-confirm"] .o2-btn--danger'))
    await settle()
    expect(H.calls.some((c) => c.method === 'delete' && c.path === '/organization/assemble/control/person/p-1')).toBe(true)
    expect(host.querySelector('[data-testid="org-person-detail"]')).toBeNull()
    app.unmount(); host.remove()
  })

  it('⑦已锁定人员显示「解锁」并调 GET unlock', async () => {
    H.people = [{ id: 'p-1', name: '张工', mobile: '13800000000', email: 'zhang@example.test', unitId: 'unit-7', status: 'lock' }]
    H.loginAccount = { id: 'u-1', locked: true }
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle()
    click(host.querySelector('[data-testid="org-person-list"] .person-link'))
    await settle()
    expect(host.querySelector('[data-testid="org-person-lock-toggle"]')?.textContent).toContain('解锁')
    click(host.querySelector('[data-testid="org-person-lock-toggle"]'))
    await settle()
    expect(H.calls.filter((c) => (c.method === 'put' && c.path === '/person/u-1') || (c.method === 'get' && c.path === '/organization/assemble/control/person/unlock/p-1')).map((c) => c.method + ' ' + c.path)).toEqual(['put /person/u-1', 'get /organization/assemble/control/person/unlock/p-1'])
    app.unmount(); host.remove()
  })
})
