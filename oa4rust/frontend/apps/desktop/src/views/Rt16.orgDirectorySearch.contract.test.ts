// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t16 BUG-D 行为级活断言：通讯录按部门查人必须走支持 unitId/name 的权威分页端点。
 * 真挂载 OrgDirectoryView，真走门面链，真抓 HTTP 动词/路径/body，禁止键盘可达类伪绿。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref, unref, watch } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  depts: [] as Record<string, unknown>[],
  people: [] as Record<string, unknown>[],
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/departments/tree') return Promise.resolve({ data: { data: H.depts }, type: 'success', message: '' })
      return Promise.resolve({ data: {}, type: 'success', message: '' })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      if (path === '/organization/assemble/control/person/list/filter/1/size/20') {
        return Promise.resolve({ data: { count: H.people.length, page: 1, size: 20, data: H.people }, type: 'success', message: '' })
      }
      if (path.startsWith('/person/detail/')) {
        return Promise.resolve({ data: { name: '张工', credential: 'zhang', unitName: '研发部', cell: '13800000000', email: 'zhang@example.test' }, type: 'success', message: '' })
      }
      return Promise.resolve({ data: null, type: 'error', message: '旧端点不支持 unitId/name' })
    },
    put: (path: string, body?: unknown) => { H.calls.push({ method: 'put', path, body }); return Promise.resolve({ data: {}, type: 'success', message: '' }) },
    delete: (path: string) => { H.calls.push({ method: 'delete', path, body: undefined }); return Promise.resolve({ data: {}, type: 'success', message: '' }) },
  },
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

async function mountView() {
  const { default: View } = await import('./OrgDirectoryView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle(host, 100)
  return { host, app }
}
async function settle(host: HTMLElement, n = 100): Promise<void> { for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() } }
function click(node: Element | null): void { (node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })) }
function postCalls(): Array<{ method: string; path: string; body: unknown }> { return H.calls.filter((c) => c.method === 'post') }

beforeEach(() => {
  H.calls.length = 0
  H.depts = [{ id: 'unit-7', name: '研发部' }]
  H.people = [{ id: 'p-1', name: '张工', unique: 'zhang' }]
})

describe('t16 BUG-D：按部门查人走权威端点，零 type=error / role=alert', () => {
  it('①初始挂载只 GET /departments/tree，零 POST 名册、零 role=alert', async () => {
    const { host, app } = await mountView()
    expect(H.calls.map((c) => c.path)).toEqual(['/departments/tree'])
    expect(host.querySelector('[role="alert"]')).toBeNull()
    expect(host.querySelector('[data-testid="org-dept-tree"] .dept-link')?.textContent?.trim()).toBe('研发部')
    expect(host.querySelector('[data-testid="org-person-list"]')).toBeNull()
    app.unmount()
  })
  it('②点部门真发 POST /person/list/filter/1/size/20 + body.unitId，名册渲染且零错误', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle(host)
    const posts = postCalls()
    expect(posts.length).toBe(1)
    expect(posts[0]!.path).toBe('/organization/assemble/control/person/list/filter/1/size/20')
    expect((posts[0]!.body as Record<string, unknown>).unitId).toBe('unit-7')
    expect(posts.some((c) => c.path === '/express/person/list')).toBe(false)
    expect(host.querySelector('[role="alert"]')).toBeNull()
    expect(host.querySelector('[data-testid="org-person-list"] .person-link')?.textContent?.trim()).toBe('张工')
    app.unmount()
  })
  it('③搜索真带 body.name + body.unitId，仍走权威端点', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle(host)
    const input = host.querySelector('#org-person-q') as HTMLInputElement
    input.value = '张'
    input.dispatchEvent(new Event('input', { bubbles: true }))
    await settle(host)
    const form = host.querySelector('[data-testid="org-person-search"]') as HTMLFormElement
    form.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }))
    await settle(host)
    const posts = postCalls()
    const last = posts[posts.length - 1]!
    expect(last.path).toBe('/organization/assemble/control/person/list/filter/1/size/20')
    expect((last.body as Record<string, unknown>).name).toBe('张')
    expect((last.body as Record<string, unknown>).unitId).toBe('unit-7')
    expect(host.querySelector('[role="alert"]')).toBeNull()
    app.unmount()
  })
  it('④点人员开详情抽屉，关闭后抽屉消失', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle(host)
    click(host.querySelector('[data-testid="org-person-list"] .person-link'))
    await settle(host)
    expect(host.querySelector('[data-testid="org-person-detail"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="org-person-detail"]')?.getAttribute('role')).toBe('dialog')
    click(host.querySelector('[aria-label="关闭人员详情"]'))
    await settle(host)
    expect(host.querySelector('[data-testid="org-person-detail"]')).toBeNull()
    expect(host.querySelector('[role="alert"]')).toBeNull()
    app.unmount()
  })
})
