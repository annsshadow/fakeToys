// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R23 行为断言（t777）：日志查看器三区块 IA、刷新真取数、搜索真过滤。
 *
 * 取代 R23.logViewerSections.contract.test.ts 里的模板切片断言（it1/it3 与 it2 的可行为化部分）。
 * 复用的挂载方式与 R603 相同：mock @oa4rust/sdk 传输层 + vue-query + URL.createObjectURL。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  rows: [] as Record<string, unknown>[],
  gets: [] as string[],
  queries: [] as Array<{ refetch: () => Promise<unknown> }>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.gets.push(path)
      return Promise.resolve({
        success: true,
        data: { data: H.rows, count: H.rows.length, size: H.rows.length, type: 'success' },
      })
    },
    post: () => Promise.resolve({ success: true, data: {} }),
    put: () => Promise.resolve({ success: true, data: {} }),
    delete: () => Promise.resolve({ success: true, data: {} }),
  },
  ApiError: class ApiError extends Error {
    status = 0
  },
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isError = ref(false)
    const isLoading = ref(true)
    Promise.resolve()
      .then(async () => {
        data.value = await opts.queryFn()
      })
      .catch((err) => {
        error.value = err
        isError.value = true
      })
      .finally(() => {
        isLoading.value = false
      })
    const refetch = () =>
      Promise.resolve(opts.queryFn())
        .then((v) => {
          data.value = v
        })
        .catch(() => {})
    const q = { data, error, isLoading, isError, isFetching: ref(false), refetch }
    H.queries.push(q)
    return q
  },
  useQueryClient: () => ({
    // 刷新按钮走 useListError 的 reload → invalidateQueries：这里让它真的触发 refetch，
    // 否则「刷新真取数」无法被观测。
    invalidateQueries: () => {
      for (const q of H.queries) void q.refetch()
    },
  }),
}))

const ROWS = [
  { id: '1', create_time: '2026-12-01 10:00', app_id: 'a1', operation_type: 'create', operation_level: 'info', person_id: 'p1', ip_address: '1.2.3.4', operation_detail: '创建文档' },
  { id: '2', create_time: '2026-12-02 10:00', app_id: 'a2', operation_type: 'archive', operation_level: 'warn', person_id: 'p2', ip_address: '5.6.7.8', operation_detail: '归档' },
]

async function mountViewer() {
  const { default: View } = await import('./LogViewerApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

describe('R23 行为：三区块 IA + 刷新真取数 + 搜索真过滤', () => {
  beforeEach(() => {
    H.rows = ROWS
    H.gets = []
    H.queries = []
    ;(URL as any).createObjectURL = vi.fn(() => 'blob:test')
    ;(URL as any).revokeObjectURL = vi.fn()
  })

  it('三个 role=region 分区的 aria-label 按 标题刷新 → 日志筛选 → 日志结果 排序', async () => {
    const { host, unmount } = await mountViewer()
    const regions = [...host.querySelectorAll('section[role="region"]')]
    const labels = regions.map((r) => r.getAttribute('aria-label'))
    expect(labels.slice(0, 3)).toEqual(['页面标题与刷新', '日志筛选', '日志结果'])
    unmount()
  })

  it('根容器锚点存在（page testid / o2-brand / b5-title）', async () => {
    const { host, unmount } = await mountViewer()
    expect(host.querySelector('[data-testid="log-viewer-page"]')).not.toBeNull()
    expect(host.querySelector('.o2-brand')).not.toBeNull()
    expect(host.querySelector('.b5-title')).not.toBeNull()
    unmount()
  })

  it('刷新按钮真的重新取数（@click=loadData 的行为版）', async () => {
    const { host, unmount } = await mountViewer()
    const before = H.gets.length
    const refresh = host.querySelector('.btn-refresh') as HTMLButtonElement
    expect(refresh).not.toBeNull()
    refresh.click()
    await new Promise((r) => setTimeout(r, 10))
    await nextTick()
    expect(H.gets.length, '刷新必须重新请求').toBeGreaterThan(before)
    unmount()
  })

  it('搜索框输入真的过滤结果行', async () => {
    const { host, unmount } = await mountViewer()
    const search = host.querySelector('.search-input') as HTMLInputElement
    expect(search).not.toBeNull()
    const rowsAll = host.querySelectorAll('tbody tr').length
    expect(rowsAll).toBe(2)
    search.value = 'archive'
    search.dispatchEvent(new Event('input'))
    await nextTick()
    expect(host.querySelectorAll('tbody tr').length).toBe(1)
    unmount()
  })
})
