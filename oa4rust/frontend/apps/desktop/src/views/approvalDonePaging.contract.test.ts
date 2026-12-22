// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t391 已办分页回归：`listDone` 是分页端点，视图必须把 page/pageSize 接进
 * queryKey 与真实请求，并渲染分页控件；总数取 legacy 信封的 count。
 *
 * 可证伪：把分页拆掉（写死 listDone(1, 20) / 删掉 <Pagination>）时，
 * 「共 42 条」与「下一页」两条断言必然变红。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const queries: any[] = []
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    queries.push(opts)
    Promise.resolve().then(async () => {
      try {
        data.value = await opts.queryFn()
      } catch (err) {
        error.value = err
      } finally {
        isLoading.value = false
      }
    })
    return { data, error, isLoading, refetch: () => {} }
  },
}))

const calls: Array<{ verb: string; path: string }> = []
let doneResponse: any = { data: { data: [] }, count: 0 }
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      calls.push({ verb: 'get', path })
      return doneResponse
    }),
    post: vi.fn(async () => ({ data: [] })),
    put: vi.fn(async () => ({ data: [] })),
    delete: vi.fn(async () => ({ data: [] })),
  },
  useSession: () => ({ state: { user: null } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

const DONE = (page: number, size: number) =>
  `/processplatform/assemble/surface/taskcompleted/list/my/paging/${page}/size/${size}`

async function mountDone() {
  const { default: View } = await import('./ApprovalDoneView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}

async function flush() {
  for (let i = 0; i < 40; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

describe('t391 已办分页：page/pageSize 真接入请求与 queryKey', () => {
  beforeEach(() => {
    calls.length = 0
    queries.length = 0
    doneResponse = { data: { data: [{ id: 'd1', title: '已办行' }] }, count: 42 }
  })

  it('首屏请求第 1 页，并用信封 count 显示总数', async () => {
    const { host, app } = await mountDone()
    await flush()
    expect(calls.map((c) => c.path)).toContain(DONE(1, 20))
    expect(host.textContent, '总数未取信封 count').toContain('共 42 条')
    app.unmount()
    host.remove()
  })

  it('点下一页：queryKey 与真实请求都推进到第 2 页', async () => {
    const { host, app } = await mountDone()
    await flush()
    const next = [...host.querySelectorAll('button')].find((b) =>
      (b.textContent ?? '').includes('下一页'),
    ) as HTMLButtonElement | undefined
    expect(next, '缺少下一页按钮（分页控件未渲染）').toBeTruthy()
    next!.click()
    await flush()
    expect(queries[0].queryKey.value).toEqual(['r16', 'approval', 'done', 2, 20])
    await queries[0].queryFn()
    expect(calls.map((c) => c.path)).toContain(DONE(2, 20))
    app.unmount()
    host.remove()
  })

  it('改每页条数：回到第 1 页并按新 size 请求', async () => {
    const { host, app } = await mountDone()
    await flush()
    const select = host.querySelector('select[aria-label="每页条数"]') as HTMLSelectElement | null
    expect(select, '缺少每页条数选择器').toBeTruthy()
    select!.value = '10'
    select!.dispatchEvent(new Event('change'))
    await flush()
    expect(queries[0].queryKey.value).toEqual(['r16', 'approval', 'done', 1, 10])
    app.unmount()
    host.remove()
  })
})
