// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 日历「今天」业务日计算的循环不变式（t743，R251 的行为版）。
 *
 * 原来的契约靠读源码结构断言「businessToday 在循环外只算一次」。这里改为真挂载
 * CalendarApp，对 calendarBusinessToday 计数：一次渲染只允许调用一次（缺陷实现是 28~31 次）。
 */

import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({ bizCalls: 0 }))

vi.mock('../utils/calendarGrid', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../utils/calendarGrid')>()
  return {
    ...actual,
    calendarBusinessToday: (...args: Parameters<typeof actual.calendarBusinessToday>) => {
      H.bizCalls += 1
      return actual.calendarBusinessToday(...args)
    },
  }
})

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: async () => ({ type: 'success', data: [], count: 0 }),
    post: async () => ({ type: 'success', data: {} }),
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

async function mountCalendar() {
  const { default: View } = await import('./CalendarApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
  return {
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

describe('CalendarApp：业务日计算是循环不变式（行为）', () => {
  it('一次挂载只调用 calendarBusinessToday 一次（缺陷实现会调 28 次以上）', async () => {
    H.bizCalls = 0
    const { unmount } = await mountCalendar()
    // 初始渲染 + 一次响应式更新 = 2 次；缺陷实现（循环内调用）是 28~31 次。
    expect(H.bizCalls, `实际调用 ${H.bizCalls} 次`).toBeLessThanOrEqual(2)
    unmount()
  })
})
