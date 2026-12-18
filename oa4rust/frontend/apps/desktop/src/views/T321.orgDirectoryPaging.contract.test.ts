// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t321 行为级回归：通讯录名册分页。
 *
 * 缺陷：OrgDirectoryView.vue 由 OrgDirectoryApp.vue 重写而来时丢了分页，
 * `searchPeople(body)` 不传 page/size（后端默认 page=1/size=20），部门超过
 * 20 人时第 21 人起在 UI 上完全不可见，且「{{ people.length }} 人」看起来像全部。
 *
 * 本文件真挂载视图、真走门面链、真抓 HTTP 路径里的 page/size，不 mock 视图逻辑。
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
      const m = /^\/organization\/assemble\/control\/person\/list\/filter\/(\d+)\/size\/(\d+)$/.exec(path)
      if (m) {
        const page = Number(m[1])
        const size = Number(m[2])
        const start = (page - 1) * size
        return Promise.resolve({
          data: { count: H.people.length, page, size, data: H.people.slice(start, start + size) },
          type: 'success',
          message: '',
        })
      }
      if (path.startsWith('/person/detail/')) {
        return Promise.resolve({ data: { name: '张工', credential: 'zhang', unitName: '研发部' }, type: 'success', message: '' })
      }
      return Promise.resolve({ data: null, type: 'error', message: 'unexpected endpoint ' + path })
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
async function settle(host: HTMLElement, n = 100): Promise<void> { for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() } void host }
function click(node: Element | null): void { (node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })) }
function postCalls(): Array<{ method: string; path: string; body: unknown }> { return H.calls.filter((c) => c.method === 'post' && c.path.includes('/person/list/filter/')) }
const rows = (host: HTMLElement) => host.querySelectorAll('[data-testid="org-person-list"] li.person-row')
const btn = (host: HTMLElement, id: string) => host.querySelector(`[data-testid="${id}"]`) as HTMLButtonElement | null
const countText = (host: HTMLElement) => host.querySelector('[data-testid="org-person-count"]')?.textContent ?? ''

beforeEach(() => {
  H.calls.length = 0
  H.depts = [{ id: 'unit-7', name: '研发部' }, { id: 'unit-8', name: '测试部' }]
  // 21 人：第 21 人只会在第 2 页出现。
  H.people = Array.from({ length: 21 }, (_, i) => ({ id: 'p-' + (i + 1), name: '成员' + (i + 1), unique: 'u' + (i + 1) }))
})

describe('t321 通讯录名册分页', () => {
  it('① 21 条数据时能翻到第 2 页看到第 21 人', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle(host)
    expect(rows(host).length, '第 1 页应显示 20 人').toBe(20)
    const next = btn(host, 'org-person-next')
    expect(next, '必须渲染「下一页」按钮').toBeTruthy()
    click(next)
    await settle(host)
    expect(postCalls().at(-1)!.path, '第 2 页必须带 page=2').toBe('/organization/assemble/control/person/list/filter/2/size/20')
    expect(rows(host).length, '第 2 页只剩 1 人').toBe(1)
    expect(host.querySelector('[data-testid="org-person-list"]')?.textContent).toContain('成员21')
    app.unmount()
  })

  it('② 切部门后 page 重置为 1', async () => {
    const { host, app } = await mountView()
    const deptLinks = host.querySelectorAll('[data-testid="org-dept-tree"] .dept-link')
    click(deptLinks[0]!)
    await settle(host)
    click(btn(host, 'org-person-next'))
    await settle(host)
    expect(postCalls().at(-1)!.path).toContain('/2/size/20')
    click(host.querySelectorAll('[data-testid="org-dept-tree"] .dept-link')[1]!)
    await settle(host)
    expect(postCalls().at(-1)!.path, '切部门后的最后一次请求必须是第 1 页').toBe('/organization/assemble/control/person/list/filter/1/size/20')
    expect(countText(host)).toContain('第 1 页')
    app.unmount()
  })

  it('③ 首页「上一页」禁用', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle(host)
    expect(btn(host, 'org-person-prev')?.disabled, '第 1 页上一页必须禁用').toBe(true)
    expect(btn(host, 'org-person-next')?.disabled, '有第 2 页时下一页可用').toBe(false)
    app.unmount()
  })

  it('④ 末页「下一页」禁用', async () => {
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle(host)
    click(btn(host, 'org-person-next'))
    await settle(host)
    expect(btn(host, 'org-person-next')?.disabled, '末页下一页必须禁用').toBe(true)
    expect(btn(host, 'org-person-prev')?.disabled).toBe(false)
    // 人数显示必须反映分页形态，不能再拿本页条数冒充总数。
    expect(countText(host)).toContain('共 21 人')
    app.unmount()
  })
})
