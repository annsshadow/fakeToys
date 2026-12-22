// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * RecycleApp 行为断言（t794）：回收站业务区块、列表行与操作按钮改为挂载 DOM 断言。
 *
 * 取代 RecycleApp.business.contract.test.ts 的模板文本断言（保留：`/api/` 负向与
 * `loadRecycleTwin` 函数不存在的源码级断言）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  items: [] as Record<string, unknown>[],
  calls: [] as Array<{ verb: string; path: string }>,
}))

vi.mock('@oa4rust/sdk', () => {
  const record = (verb: string) => async (path: string) => {
    H.calls.push({ verb, path })
    return { type: 'success', data: H.items, count: H.items.length }
  }
  return {
    api: {
      get: record('get'),
      post: record('post'),
      put: record('put'),
      delete: record('delete'),
      upload: async () => ({ type: 'success', data: {} }),
    },
    useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
  }
})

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

async function mountRecycle() {
  const { default: View } = await import('./RecycleApp.vue')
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

describe('RecycleApp 行为：业务区块与列表操作', () => {
  beforeEach(() => {
    H.items = [{ id: 'i-1', name: '文件 A', deleteTime: '2026-12-01 10:00' }]
    H.calls = []
  })

  it('四个业务区块 testid 都存在，概览/批量操作/回收项目文案可见', async () => {
    const { host, unmount } = await mountRecycle()
    for (const id of ['recycle-header', 'recycle-stats', 'recycle-toolbar', 'recycle-list']) {
      expect(host.querySelector(`[data-testid="${id}"]`), `缺少 ${id}`).not.toBeNull()
    }
    for (const text of ['回收站', '回收概览', '批量操作', '回收项目']) {
      expect(host.textContent, text).toContain(text)
    }
    unmount()
  })

  it('副标题描述业务语义，不暴露 API 路径', async () => {
    const { host, unmount } = await mountRecycle()
    expect(host.textContent).toContain('已删除项目的恢复与永久清理')
    expect(host.textContent).not.toContain('/api/')
    unmount()
  })

  it('回收列表渲染表头与行，每行带恢复/永久删除按钮', async () => {
    const { host, unmount } = await mountRecycle()
    const list = host.querySelector('[data-testid="recycle-list"]') as HTMLElement
    // 行结构由视图自定：断言数据行的内容与两个操作按钮出现在列表区内。
    expect(list.textContent).toContain('文件 A')
    const buttons = [...list.querySelectorAll('button')].map((b) => (b.textContent ?? '').trim())
    expect(buttons.some((t) => t.includes('恢复')), buttons.join(',')).toBe(true)
    expect(buttons.some((t) => t.includes('永久删除')), buttons.join(',')).toBe(true)
    unmount()
  })

  it('批量操作区有刷新与清空回收站按钮', async () => {
    const { host, unmount } = await mountRecycle()
    const bar = host.querySelector('[data-testid="recycle-toolbar"]') as HTMLElement
    expect(bar.textContent).toContain('刷新列表')
    expect(bar.textContent).toContain('清空回收站')
    unmount()
  })
})
