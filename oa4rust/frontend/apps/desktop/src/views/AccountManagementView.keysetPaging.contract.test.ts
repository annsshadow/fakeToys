// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t425 M-4：账号管理页不得只取前 100 条后静默丢人。
 *
 * 旧实现固定 `GET /person/list/-/next/100` 再客户端切片：第 101 个账号永远看不到。
 * 修后：用服务端 keyset 游标（上一页末行 unique_id）追加加载，并显示服务端总数。
 *
 * 可证伪：删掉「加载更多」或不再带游标 → 本用例的第二次 GET 与第 101 行断言都会红。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as string[],
}))

function personRows(from: number, to: number): Array<Record<string, unknown>> {
  const rows: Array<Record<string, unknown>> = []
  for (let i = from; i <= to; i++) {
    rows.push({
      id: `u-${i}`,
      unique_id: `p-${i}`,
      name: `账号 ${i}`,
      mobile: '',
      email: '',
      locked: false,
    })
  }
  return rows
}

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      H.calls.push(path)
      if (path === '/person/list/-/next/100') {
        return { data: personRows(1, 100), count: 150, type: 'success' }
      }
      if (path === '/person/list/p-100/next/100') {
        return { data: personRows(101, 150), count: 150, type: 'success' }
      }
      if (path.includes('/departments/tree')) return { data: [], type: 'success' }
      return { data: [], type: 'success' }
    }),
    post: vi.fn(async () => ({ data: {}, type: 'success' })),
    put: vi.fn(async () => ({ data: {}, type: 'success' })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '员工', roles: [] } } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((v: unknown) => {
        data.value = v
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
    return {
      data,
      error,
      isLoading,
      isError,
      refetch: () => {
        Promise.resolve(opts.queryFn()).then((v: unknown) => {
          data.value = v
        })
      },
    }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

async function mountView() {
  const { default: View } = await import('./AccountManagementView.vue')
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
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

async function settle(n = 40): Promise<void> {
  for (let i = 0; i < n; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

function byTestId(host: HTMLElement, id: string): HTMLElement | null {
  return host.querySelector(`[data-testid="${id}"]`) as HTMLElement | null
}

function buttonByText(host: HTMLElement, label: string): HTMLButtonElement | null {
  return (
    (Array.from(host.querySelectorAll('button')).find((b) => b.textContent?.trim() === label) as
      | HTMLButtonElement
      | undefined) ?? null
  )
}

beforeEach(() => {
  H.calls.length = 0
})

describe('t425 账号管理服务端 keyset 分页', () => {
  it('超过 100 条时可继续加载，第 101 条可见且无重复', async () => {
    const { host, app } = await mountView()

    // 首屏只取了一页，但页面必须知道服务端总数并给出「加载更多」。
    expect(H.calls).toContain('/person/list/-/next/100')
    const note = byTestId(host, 'am-paging-note')
    expect(note?.textContent ?? '').toContain('已从服务端加载 100')
    expect(note?.textContent ?? '').toContain('共 150')
    const more = byTestId(host, 'am-load-more') as HTMLButtonElement | null
    expect(more, '满页时必须提供「加载更多」，不得静默截断').not.toBeNull()

    more!.click()
    await settle()

    // 第二次请求带上一页末行的 unique_id 作游标。
    expect(H.calls).toContain('/person/list/p-100/next/100')
    expect(byTestId(host, 'am-paging-note')?.textContent ?? '').toContain('已从服务端加载 150')
    expect(byTestId(host, 'am-load-more'), '已取全时不应再给按钮').toBeNull()

    // 翻到第 6 页（每页 20 条）能看到第 101 个账号：证明不是只加了总数、列表仍是 100 条。
    const next = () => buttonByText(host, '下一页')
    for (let i = 0; i < 5; i++) {
      next()!.click()
      await settle(5)
    }
    expect(host.textContent ?? '').toContain('账号 101')

    // 无重复：同一账号键只渲染一次（列表行数 == 当前页应有的 20 条）。
    const keys = Array.from(host.querySelectorAll('.o2-table-row')).map((r) => r.textContent ?? '')
    expect(new Set(keys).size).toBe(keys.length)

    app.unmount()
    host.remove()
  })
})
