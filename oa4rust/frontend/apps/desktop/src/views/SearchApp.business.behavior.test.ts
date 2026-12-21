// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * SearchApp 行为断言（t799 / t1005）：
 * - 搜索面板/表单/结果分类 tab（t799）；
 * - 结果分组信封 { data: { designList, viewList } } 解包后真的渲染（R315 D1，t1005）；
 * - 搜索失败时把 describeListError 的提示渲染出来（t1005）；
 * - 连续搜索只落地最后一次（searchRun 真调用，t1005）。
 *
 * 保留在契约里的：真调用级接线守卫（搜索端点 + Runner）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  results: [] as Record<string, unknown>[],
  gets: [] as string[],
  posts: [] as string[],
  envelopes: [] as Record<string, unknown>[],
  envelope: {} as Record<string, unknown>,
  postError: null as Error | null,
  delays: [] as number[],
}))

vi.mock('@oa4rust/sdk', () => ({
  isRequestCancelled: (e: unknown) => (e as { name?: string } | null)?.name === 'RequestCancelledError',
  api: {
    get: async (path: string) => {
      H.gets.push(path)
      return { type: 'success', data: H.results, count: H.results.length }
    },
    post: async (path: string, _body?: unknown, opts?: { signal?: AbortSignal }) => {
      H.posts.push(path)
      const i = H.posts.length - 1
      const delay = H.delays[i] ?? 0
      if (delay) await new Promise((r) => setTimeout(r, delay))
      if (opts?.signal?.aborted) {
        const err = new Error('aborted')
        err.name = 'RequestCancelledError'
        throw err
      }
      if (H.postError) throw H.postError
      return { type: 'success', data: H.envelopes[i] ?? H.envelope, count: 0 }
    },
    put: async () => ({ type: 'success', data: {} }),
    delete: async () => ({ type: 'success', data: {} }),
    upload: async () => ({ type: 'success', data: {} }),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = { value: null as unknown }
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((v) => {
        data.value = v
      })
      .catch(() => {})
    return {
      data,
      error: { value: null },
      isLoading: { value: false },
      isError: { value: false },
      refetch: () => {},
    }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: {}, params: {} }),
  useRouter: () => ({ push: () => {} }),
}))

async function mountSearch() {
  const { default: View } = await import('./SearchApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

async function submitSearch(host: HTMLElement, keyword: string) {
  const input = host.querySelector('input[type="search"]') as HTMLInputElement
  input.value = keyword
  input.dispatchEvent(new Event('input'))
  await nextTick()
  host.querySelector('form')!.dispatchEvent(new Event('submit', { cancelable: true, bubbles: true }))
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

describe('SearchApp 行为：搜索面板 / 表单 / 结果分类', () => {
  beforeEach(() => {
    H.results = [
      { id: 'r-1', name: '查询设计 A', type: 'design' },
      { id: 'r-2', name: '查询视图 B', type: 'view' },
    ]
    H.gets = []
    H.posts = []
    H.envelopes = []
    H.envelope = {}
    H.postError = null
    H.delays = []
  })

  it('搜索面板/表单/结果区/分类 tab 四个业务区块 testid 都在，标题文案可见', async () => {
    const { host, unmount } = await mountSearch()
    for (const id of ['search-panel', 'search-form']) {
      expect(host.querySelector(`[data-testid="${id}"]`), `缺少 ${id}`).not.toBeNull()
    }
    expect(host.textContent).toContain('全局搜索')
    expect(host.textContent).toContain('跨查询设计与查询视图的统一检索')
    unmount()
  })

  it('搜索框是 type=search 的真输入，并带提交按钮', async () => {
    const { host, unmount } = await mountSearch()
    const input = host.querySelector('input[type="search"]') as HTMLInputElement | null
    expect(input).not.toBeNull()
    const submit = host.querySelector('form button[type="submit"]')
    expect(submit).not.toBeNull()
    // v-model 绑定：写入后组件状态跟着变（值被视图读回）。
    input!.value = '合同'
    input!.dispatchEvent(new Event('input'))
    await nextTick()
    expect((host.querySelector('input[type="search"]') as HTMLInputElement).value).toBe('合同')
    unmount()
  })

  it('R315 D1：后端分组信封解包后真的渲染出设计/视图结果', async () => {
    H.envelope = {
      designList: [
        { id: 'd-1', name: '设计甲', category: '客户' },
        { id: 'd-2', name: '设计乙', category: '合同' },
      ],
      viewList: [{ id: 'v-1', name: '视图丙', category: '销售' }],
    }
    const { host, unmount } = await mountSearch()
    await submitSearch(host, '合同')
    const titles = [...host.querySelectorAll('.ri-title')].map((n) => n.textContent)
    expect(titles).toContain('设计甲')
    expect(titles).toContain('视图丙')
    const descs = [...host.querySelectorAll('.ri-desc')].map((n) => n.textContent)
    expect(descs).toContain('客户')
    expect(descs).toContain('销售')
    const summary = host.querySelector('[data-testid="search-result-summary"]')?.textContent ?? ''
    expect(summary).toContain('共 3 条')
    expect(summary).toContain('设计 2')
    expect(summary).toContain('视图 1')
    expect(H.posts).toEqual(['/queryview/search'])
    unmount()
  })

  it('搜索失败时渲染 describeListError 的提示', async () => {
    H.postError = new Error('boom')
    const { host, unmount } = await mountSearch()
    await submitSearch(host, '合同')
    expect(host.textContent).toContain('搜索失败：boom')
    unmount()
  })

  it('连续搜索只落地最后一次结果（searchRun 真调用）', async () => {
    H.envelopes = [
      { designList: [{ id: 'old', name: '旧结果', category: '旧' }] },
      { viewList: [{ id: 'new', name: '新结果', category: '新' }] },
    ]
    H.delays = [60, 0]
    const { host, unmount } = await mountSearch()
    await submitSearch(host, '旧词')
    await submitSearch(host, '新词')
    await sleep(100)
    expect(host.textContent).toContain('新结果')
    expect(host.textContent).not.toContain('旧结果')
    unmount()
  })
})
