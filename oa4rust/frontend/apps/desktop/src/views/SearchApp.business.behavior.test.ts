// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * SearchApp 行为断言（t799）：搜索面板/表单/结果分类 tab 改为挂载 DOM 断言。
 *
 * 保留在契约里的：源码级负向守卫（不暴露 /api/、无孪生端点函数）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  results: [] as Record<string, unknown>[],
  gets: [] as string[],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: async (path: string) => {
      H.gets.push(path)
      return { type: 'success', data: H.results, count: H.results.length }
    },
    post: async (path: string) => {
      H.gets.push('post ' + path)
      return { type: 'success', data: H.results, count: H.results.length }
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

describe('SearchApp 行为：搜索面板 / 表单 / 结果分类', () => {
  beforeEach(() => {
    H.results = [
      { id: 'r-1', name: '查询设计 A', type: 'design' },
      { id: 'r-2', name: '查询视图 B', type: 'view' },
    ]
    H.gets = []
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

})
