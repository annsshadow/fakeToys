// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #495：关联登录账号候选加载失败不得静默折叠为空列表，
 * 必须给出可见错误提示并保留重试入口（回滚 one-shot 标志）。
 */
import { createApp, h, nextTick, ref, unref, watch } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body: unknown }>,
  failCandidates: true,
  candidates: [{ uniqueId: 'alice', name: '爱丽丝' }, { uniqueId: 'bob', name: '鲍勃' }],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path, body: undefined })
      if (path === '/departments/tree') return Promise.resolve({ data: { data: [{ id: 'unit-7', name: '研发部' }] }, type: 'success', message: '' })
      if (path === '/person/list/-/next/100') {
        if (H.failCandidates) return Promise.reject(new Error('候选服务 500'))
        return Promise.resolve({ data: { data: H.candidates }, type: 'success', message: '' })
      }
      if (path === '/person/u-1') return Promise.resolve({ data: { id: 'u-1', locked: false }, type: 'success', message: '' })
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      if (path === '/organization/assemble/control/person/list/filter/1/size/20') {
        return Promise.resolve({ data: { count: 1, page: 1, size: 20, data: [{ id: 'p-1', name: '张工', unitId: 'unit-7', status: 'active' }] }, type: 'success', message: '' })
      }
      if (path.startsWith('/person/detail/')) return Promise.resolve({ data: { name: '张工', person: 'u-1' }, type: 'success', message: '' })
      return Promise.resolve({ data: true, type: 'success', message: '' })
    },
    put: (path: string, body?: unknown) => { H.calls.push({ method: 'put', path, body }); return Promise.resolve({ data: true, type: 'success', message: '' }) },
    delete: (path: string) => { H.calls.push({ method: 'delete', path, body: undefined }); return Promise.resolve({ data: true, type: 'success', message: '' }) },
  },
  ApiError: class ApiError extends Error { status: number; constructor(message: string, status = 0) { super(message); this.name = 'ApiError'; this.status = status } },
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
      Promise.resolve(opts.queryFn?.()).then((v: unknown) => { data.value = v; error.value = null; isError.value = false }).catch((e: unknown) => { error.value = e; isError.value = true })
    }
    run()
    watch([() => enabledOf(), keyOf], () => run())
    return { data, error, isLoading, isError, refetch: () => { run(); return Promise.resolve() } }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

async function settle(): Promise<void> { for (let i = 0; i < 80; i++) { await Promise.resolve(); await nextTick() } }
function click(node: Element | null): void { (node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })) }

beforeEach(() => {
  H.calls = []
  H.failCandidates = true
  document.body.innerHTML = ''
})

describe('#495 OrgDirectoryView 候选加载失败提示与重试', () => {
  it('listLoginAccounts 失败时显示错误提示并允许重试恢复候选', async () => {
    const { default: View } = await import('./OrgDirectoryView.vue')
    const host = document.createElement('div')
    document.body.appendChild(host)
    const app = createApp(View)
    app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
    app.mount(host)
    await settle()
    click(host.querySelector('[data-testid="org-dept-tree"] .dept-link'))
    await settle()
    click(host.querySelector('[data-testid="org-person-list"] .person-link'))
    await settle()
    click(host.querySelector('[data-testid="org-person-link-toggle"]'))
    await settle()

    const candidateCalls = () => H.calls.filter((c) => c.path === '/person/list/-/next/100')
    expect(candidateCalls()).toHaveLength(1)
    const alert = host.querySelector('[data-testid="org-person-link-candidate-error"]')
    expect(alert?.textContent, '失败必须给出可见提示，不能静默折叠为空列表').toContain('候选服务 500')
    const retry = host.querySelector('[data-testid="org-person-link-candidate-retry"]')
    expect(retry, '失败后必须提供重试入口').not.toBeNull()

    H.failCandidates = false
    click(retry)
    await settle()
    expect(candidateCalls()).toHaveLength(2)
    expect(host.querySelector('[data-testid="org-person-link-candidate-error"]')).toBeNull()
    expect(host.querySelectorAll('#org-link-accounts option')).toHaveLength(H.candidates.length)
    app.unmount()
    host.remove()
  })
})
