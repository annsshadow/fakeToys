// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R559（t180）桌面收藏页链接解析契约：
 *  - 只有绝对 http(s) URL 才渲染可点 <a>（href/title 都是原文，新窗口打开）；
 *  - 站内相对路径（H5 写入的 /pages/... 深链）渲染为不可点纯文本，并标注「移动端页面」；
 *  - 空 url 仍显示「—」。
 *
 * t770：原 4 条源码文本断言 + 3 条内存变异元测试收成一支真挂载 CollectView 的行为断言
 * （启用 R515 已有 harness）。原 ④ 的 R525 正则由本支的外链 `:title` DOM 断言覆盖；
 * ⑤–⑦ 变异元测试由外部注入证明覆盖（note 127 §2）。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  rows: [] as Record<string, unknown>[],
  calls: [] as Array<{ verb: string; path: string }>,
}))

vi.mock('@oa4rust/sdk', () => {
  class PermissionError extends Error {}
  return {
    PermissionError,
    api: {
      get: (path: string) => {
        H.calls.push({ verb: 'get', path })
        return Promise.resolve(
          path === '/program/collect/list'
            ? { data: H.rows, type: 'success' }
            : { data: {}, type: 'success' },
        )
      },
      post: (path: string) => {
        H.calls.push({ verb: 'post', path })
        return Promise.resolve({ data: { created: true }, type: 'success' })
      },
      put: () => Promise.resolve({ data: {}, type: 'success' }),
      delete: (path: string) => {
        H.calls.push({ verb: 'delete', path })
        return Promise.resolve({ data: {}, type: 'success' })
      },
    },
    useSession: () => ({ state: { user: { name: '员工', roles: [] } } }),
    ApiError: class ApiError extends Error {},
    isRequestCancelled: () => false,
  }
})

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    Promise.resolve(opts.queryFn())
      .then((value: unknown) => {
        data.value = value
      })
      .catch((e: unknown) => {
        error.value = e
        isError.value = true
      })
    return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))

async function mountView(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: View } = await import('./CollectView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 60; i++) {
    await Promise.resolve()
    await nextTick()
  }
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

beforeEach(() => {
  H.calls.length = 0
  H.rows = []
  document.body.innerHTML = ''
})

describe('R559 收藏链接解析（挂载行为）', () => {
  it('外链可点且 href/title 为原文；站内不可点并标注「移动端页面」；空值显示「—」', async () => {
    H.rows = [
      { id: 'c-1', title: '外链', url: 'https://example.test/a', createTime: '2026-12-01 09:00:00' },
      { id: 'c-2', title: '站内', url: '/pages/detail/index?id=1', createTime: '2026-12-01 09:00:00' },
      { id: 'c-3', title: '空值', url: '', createTime: '2026-12-01 09:00:00' },
    ]
    const { host, unmount } = await mountView()
    try {
      const link = host.querySelector('a.collect-link') as HTMLAnchorElement | null
      expect(link, '外链没有渲染成可点 <a>').not.toBeNull()
      expect(link!.getAttribute('href')).toBe('https://example.test/a')
      expect(link!.getAttribute('title')).toBe('https://example.test/a')
      expect(link!.getAttribute('target')).toBe('_blank')

      const internal = host.querySelector('.collect-internal') as HTMLElement | null
      expect(internal, '站内路径没有渲染').not.toBeNull()
      expect(internal!.tagName, '站内路径仍渲染为链接').not.toBe('A')
      expect(internal!.getAttribute('href')).toBeNull()
      expect(internal!.textContent).toContain('移动端页面')
      expect(internal!.textContent).toContain('/pages/detail/index?id=1')

      const rows = Array.from(host.querySelectorAll('tbody tr'))
      const emptyRow = rows.find((row) => (row.textContent ?? '').includes('空值'))
      expect(emptyRow, '空值行没渲染').toBeTruthy()
      expect(emptyRow!.textContent, '空 url 没显示破折号').toContain('—')
    } finally {
      unmount()
    }
  })
})
