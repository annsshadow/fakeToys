// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t423 M-3 消息已读防抖契约。
 *
 * 缺陷：`openDetail` 每次点击都 `markRead`（含折叠点击与已读行），且无 in-flight 去重
 * → 连点「查看」会发多个重复 POST。
 *
 * 修法：只在「展开 + 仍未读」时标记，且同一 conversationId 在途时不再发。
 * 可证伪：删掉 in-flight 去重或改回无条件 markRead → 本用例的 post 次数变多（红）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  post: vi.fn(),
  resolveMarkRead: null as null | (() => void),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      if (path.includes('/message/assemble/communicate/message/inbox/paging/')) {
        return {
          data: [
            { id: 'm1', conversationId: 'c1', isRead: false, content: '甲', createTime: '' },
            { id: 'm2', conversationId: 'c2', isRead: true, content: '乙', createTime: '' },
          ],
          type: 'success',
        }
      }
      if (path.includes('/message/assemble/communicate/message/inbox/unread/count')) {
        return { data: { count: 2 }, type: 'success' }
      }
      return { data: {}, type: 'success' }
    }),
    post: (path: string, body?: unknown) => H.post(path, body),
    put: vi.fn(async () => ({ data: {} })),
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
    return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

async function mountView() {
  const { default: View } = await import('./MessageCenterView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, app }
}

async function settle(n = 60): Promise<void> {
  for (let i = 0; i < n; i++) {
    await Promise.resolve()
    await nextTick()
  }
}

function messageRows(host: HTMLElement): HTMLElement[] {
  return Array.from(host.querySelectorAll('.message-rows li')) as HTMLElement[]
}

function viewButton(row: HTMLElement): HTMLButtonElement {
  const btn = Array.from(row.querySelectorAll('button')).find((b) =>
    (b.textContent ?? '').includes('查看'),
  ) as HTMLButtonElement | undefined
  if (!btn) throw new Error('行内缺少「查看」按钮')
  return btn
}

beforeEach(() => {
  H.post.mockReset()
  H.post.mockImplementation(
    () =>
      new Promise((resolve) => {
        H.resolveMarkRead = () => resolve({ data: { updated: 1, person: 'p' }, type: 'success' })
      }),
  )
})

describe('t423 M-3 消息已读去重', () => {
  it('同一会话在途时连点只发一次；已读行与折叠不触发', async () => {
    const { host, app } = await mountView()
    const rows = messageRows(host)
    expect(rows.length).toBe(2)

    // 连点两次「查看」：第一次展开并发请求，第二次是折叠点击，但请求仍在途。
    viewButton(rows[0]!).click()
    viewButton(rows[0]!).click()
    await settle()

    expect(H.post).toHaveBeenCalledTimes(1)
    expect(H.post.mock.calls[0]![0]).toBe('/message/assemble/communicate/message/inbox/read')
    expect(H.post.mock.calls[0]![1]).toEqual({ conversationId: 'c1' })

    H.resolveMarkRead?.()
    await settle()

    // 已读行点「查看」：只展开，不再标记已读。
    viewButton(rows[1]!).click()
    await settle()
    expect(H.post).toHaveBeenCalledTimes(1)

    // 折叠刚打开且已读的行：也不再发请求。
    viewButton(rows[0]!).click()
    await settle()
    expect(H.post).toHaveBeenCalledTimes(1)

    app.unmount()
    host.remove()
  })

  // t663：这段行为原先由 R27.messageCenter.contract.test.ts 的第 7 条「读源码文本再断言」
  // 保护（断言模板里出现 @click="openDetail(row)"、不出现 markReadPath 等）。
  // 现在改为挂载组件、断真实行为：就地展开、不跳路由、未读行才发 mark_read。
  it('查看是就地展开：原位渲染详情、不跳路由、只对未读行发 mark_read', async () => {
    const before = window.location.href
    const { host, app } = await mountView()
    const rows = messageRows(host)

    viewButton(rows[0]!).click()
    await settle()

    const detail = rows[0]!.querySelector('.mc-row-detail')
    expect(detail, '展开后应在原位渲染详情区').not.toBeNull()
    expect(detail!.textContent ?? '').toContain('甲')
    expect(window.location.href, '就地展开不得改路由').toBe(before)
    const hrefs = Array.from(rows[0]!.querySelectorAll('a')).map((a) => a.getAttribute('href') ?? '')
    expect(hrefs.some((h) => h.includes('/workbench/messages/')), '不得有未注册详情路由的 href').toBe(false)

    expect(H.post).toHaveBeenCalledTimes(1)
    expect(H.post.mock.calls[0]![0]).toBe('/message/assemble/communicate/message/inbox/read')
    expect(H.post.mock.calls[0]![1]).toEqual({ conversationId: 'c1' })

    H.resolveMarkRead?.()
    await settle()
    app.unmount()
    host.remove()
  })
})
