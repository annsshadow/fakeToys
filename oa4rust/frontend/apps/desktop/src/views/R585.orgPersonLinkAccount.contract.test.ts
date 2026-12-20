// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R585：通讯录人员抽屉的「关联登录账号」入口。
 *
 * t752：原文件从 `OrgDirectoryView.vue` 切函数体再 `new Function` 执行，并带四条
 * 「改源码再执行」的变异元测试。现在真挂载视图（沿用 R575 的 harness），断言：
 * 1 七个 testid 结构齐全且候选账号来自 listLoginAccounts；
 * 2 提交关联 → PUT person/p-1，body `{person:'alice'}`；
 * 3 空账号不发请求且提示；
 * 4 成功后提示、关表单、刷新视图（列表与详情各重取一次）；
 * 5 解除关联 → body `{person:null}` 并提示。
 *
 * 原 6–9 变异元测试**删除**：覆盖者是外部注入证明（本 note 里做了一条：把关联值改坏 → 2 精确红 →
 * 还原 SHA 一致）。没有任何断言保留为纯源码判据。
 */
import { createApp, h, nextTick, ref, unref, watch } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  depts: [] as Record<string, unknown>[],
  people: [] as Record<string, unknown>[],
  candidates: [] as Record<string, unknown>[],
  personField: 'u-1' as string | null,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/departments/tree') {
        return Promise.resolve({ data: { data: H.depts }, type: 'success', message: '' })
      }
      if (path === '/person/list/-/next/100') {
        return Promise.resolve({ data: { data: H.candidates }, type: 'success', message: '' })
      }
      if (path === '/person/u-1') {
        return Promise.resolve({ data: { id: 'u-1', locked: false }, type: 'success', message: '' })
      }
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      if (path === '/organization/assemble/control/person/list/filter/1/size/20') {
        return Promise.resolve({
          data: { count: H.people.length, page: 1, size: 20, data: H.people },
          type: 'success',
          message: '',
        })
      }
      if (path.startsWith('/person/detail/')) {
        return Promise.resolve({ data: { name: '张工', person: H.personField }, type: 'success', message: '' })
      }
      return Promise.resolve({ data: true, type: 'success', message: '' })
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ method: 'put', path, body })
      return Promise.resolve({ data: true, type: 'success', message: '' })
    },
    delete: (path: string) => {
      H.calls.push({ method: 'delete', path, body: undefined })
      return Promise.resolve({ data: true, type: 'success', message: '' })
    },
  },
  ApiError: class ApiError extends Error {
    status: number
    constructor(message: string, status = 0) {
      super(message)
      this.name = 'ApiError'
      this.status = status
    }
  },
  extractErrorMessage: (response: unknown) =>
    String((response as { message?: unknown } | null)?.message ?? ''),
  useSession: () => ({ state: { value: { user: null } } }),
}))

vi.mock('vue-router', () => ({ useRoute: () => ({ params: {}, query: {} }) }))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    const enabledOf = () =>
      opts.enabled === undefined
        ? true
        : typeof opts.enabled === 'function'
          ? opts.enabled()
          : !!unref(opts.enabled)
    const keyOf = () => JSON.stringify(unref(opts.queryKey))
    const run = () => {
      if (!enabledOf()) return
      Promise.resolve(opts.queryFn?.())
        .then((value: unknown) => {
          data.value = value
          error.value = null
          isError.value = false
        })
        .catch((e: unknown) => {
          error.value = e
          isError.value = true
        })
    }
    run()
    watch([() => enabledOf(), keyOf], () => run())
    return { data, error, isLoading, isError, refetch: () => { run(); return Promise.resolve() } }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

async function settle(rounds = 100): Promise<void> {
  for (let i = 0; i < rounds; i++) {
    await Promise.resolve()
    await nextTick()
  }
}
function click(node: Element | null): void {
  ;(node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true }))
}
function setInput(host: HTMLElement, selector: string, value: string): void {
  const el = host.querySelector(selector) as HTMLInputElement
  el.value = value
  el.dispatchEvent(new Event('input', { bubbles: true }))
}
function submitForm(host: HTMLElement, selector: string): void {
  ;(host.querySelector(selector) as HTMLFormElement).dispatchEvent(
    new Event('submit', { bubbles: true, cancelable: true }),
  )
}

async function openDrawer(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./OrgDirectoryView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', {
    props: ['to'],
    setup(props: any, { slots }: any) {
      return () => h('a', { href: props.to }, slots.default?.())
    },
  })
  app.mount(host)
  await settle()
  click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
  await settle()
  click(host.querySelector('[data-testid="org-person-list"] .person-link'))
  await settle()
  return { host, app }
}

async function openLinkForm(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const mounted = await openDrawer()
  click(mounted.host.querySelector('[data-testid="org-person-link-toggle"]'))
  await settle()
  return mounted
}

const puts = () => H.calls.filter((call) => call.method === 'put')

beforeEach(() => {
  H.calls = []
  H.depts = [{ id: 'unit-7', name: '研发部' }]
  H.people = [{ id: 'p-1', name: '张工', unitId: 'unit-7', status: 'active' }]
  H.candidates = [{ uniqueId: 'alice', name: '爱丽丝' }, { uniqueId: 'bob', name: '鲍勃' }]
  H.personField = 'u-1'
  document.body.innerHTML = ''
})

describe('R585 通讯录「关联登录账号」入口（挂载行为）', () => {
  it('1 抽屉里七个 testid 结构齐全，候选账号来自 listLoginAccounts', async () => {
    const { host, app } = await openLinkForm()
    try {
      // error / notice 是条件渲染，由 3/4/5 各自的状态用例覆盖，这里只断言常驻结构。
      for (const testid of [
        'org-person-link',
        'org-person-link-toggle',
        'org-person-link-form',
        'org-person-unlink',
      ]) {
        expect(host.querySelector(`[data-testid="${testid}"]`), '缺少 testid ' + testid).not.toBeNull()
      }
      expect(host.querySelector('#org-person-link-account')).not.toBeNull()
      const options = host.querySelectorAll('#org-link-accounts option')
      expect(options.length).toBe(H.candidates.length)
      expect(
        H.calls.filter((call) => call.method === 'get' && call.path === '/person/list/-/next/100'),
      ).toHaveLength(1)
    } finally {
      app.unmount()
    }
  })

  it('2 提交关联调用 updatePerson(id, { person: account })', async () => {
    const { host, app } = await openLinkForm()
    try {
      setInput(host, '#org-person-link-account', 'alice')
      submitForm(host, '[data-testid="org-person-link-form"]')
      await settle()
      expect(puts()).toEqual([
        { method: 'put', path: '/organization/assemble/control/person/p-1', body: { person: 'alice' } },
      ])
    } finally {
      app.unmount()
    }
  })

  it('3 空账号不发请求且写入提示', async () => {
    const { host, app } = await openLinkForm()
    try {
      setInput(host, '#org-person-link-account', '   ')
      submitForm(host, '[data-testid="org-person-link-form"]')
      await settle()
      expect(puts()).toEqual([])
      expect(host.querySelector('[data-testid="org-person-link-error"]')?.textContent).toContain(
        '请输入登录账号',
      )
    } finally {
      app.unmount()
    }
  })

  it('4 关联成功后提示、关闭表单并刷新视图（列表与详情各重取）', async () => {
    const { host, app } = await openLinkForm()
    try {
      const listBefore = H.calls.filter((c) => c.path.includes('/person/list/filter')).length
      const detailBefore = H.calls.filter((c) => c.path.startsWith('/person/detail/')).length
      setInput(host, '#org-person-link-account', 'alice')
      submitForm(host, '[data-testid="org-person-link-form"]')
      await settle()
      expect(host.querySelector('[data-testid="org-person-link-notice"]')?.textContent).toContain(
        '已关联登录账号 alice',
      )
      expect(host.querySelector('[data-testid="org-person-link-form"]'), '表单未关闭').toBeNull()
      expect(H.calls.filter((c) => c.path.includes('/person/list/filter')).length).toBeGreaterThan(
        listBefore,
      )
      expect(H.calls.filter((c) => c.path.startsWith('/person/detail/')).length).toBeGreaterThan(
        detailBefore,
      )
    } finally {
      app.unmount()
    }
  })

  it('5 解除关联传 { person: null } 并提示', async () => {
    const { host, app } = await openDrawer()
    try {
      click(host.querySelector('[data-testid="org-person-unlink"]'))
      await settle()
      expect(puts()).toEqual([
        { method: 'put', path: '/organization/assemble/control/person/p-1', body: { person: null } },
      ])
      expect(host.querySelector('[data-testid="org-person-link-notice"]')?.textContent).toContain(
        '已解除登录账号关联',
      )
    } finally {
      app.unmount()
    }
  })
})
