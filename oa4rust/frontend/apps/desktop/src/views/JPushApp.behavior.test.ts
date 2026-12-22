// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * JPushApp 行为断言（t690，note 088 的 P0 第一族）。
 *
 * 取代「对源码文本断言 does not query/auto-run X」的做法：真挂载后看**实际发出的请求**。
 * - 挂载期只允许 GET；
 * - 不得 GET 只接受 POST 的写端点（create/bind/send/unbind/save/delete 类）；
 * - 至少发生一次 GET（证明页面真的取数，而不是「什么都没发」也算通过）。
 */

import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string }>,
}))

vi.mock('@oa4rust/sdk', () => {
  const record = (verb: string) => (path: string) => {
    H.calls.push({ verb, path })
    return Promise.resolve({ type: 'success', data: [], count: 0 })
  }
  return {
    api: {
      get: record('get'),
      post: record('post'),
      put: record('put'),
      delete: record('delete'),
      upload: record('upload'),
    },
    useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'], roleList: ['admin'] } } }),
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
  useMutation: (opts: { mutationFn: (...a: unknown[]) => Promise<unknown> }) => ({
    mutate: (...a: unknown[]) => void opts.mutationFn(...a),
    mutateAsync: (...a: unknown[]) => opts.mutationFn(...a),
    isPending: { value: false },
  }),
}))

vi.mock('vue-router', () => ({
  useRouter: () => ({ push: () => {} }),
  useRoute: () => ({ query: {}, params: {} }),
}))

async function mountJpush() {
  const { default: View } = await import('./JPushApp.vue')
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

/** 只接受 POST 的写端点（GET 它们就是错的）。 */
const WRITE_ONLY = /(create|bind|unbind|send|save|delete|update|remove)/i

describe('JPushApp 行为：挂载期请求面', () => {
  beforeEach(() => {
    H.calls = []
  })

  it('挂载期只发 GET，且不 GET 只接受 POST 的写端点', async () => {
    const { unmount } = await mountJpush()
    const nonGet = H.calls.filter((c) => c.verb !== 'get')
    expect(nonGet, JSON.stringify(nonGet, null, 2)).toEqual([])
    const badGet = H.calls.filter((c) => c.verb === 'get' && WRITE_ONLY.test(c.path))
    expect(badGet, JSON.stringify(badGet, null, 2)).toEqual([])
    expect(H.calls.length, '页面必须真的取数（否则本断言可被「什么都不发」骗过）').toBeGreaterThan(0)
    unmount()
  })
})
