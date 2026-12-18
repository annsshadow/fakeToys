// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t423 M-1「待我处理」卡计数契约。
 *
 * 缺陷：卡片用 `listMyTodos(1, 20)` 取总数，信封缺 `count` 时会把页长（≤20）
 * 当成精确总数显示，数字误导。
 *
 * 修法：有 count 用真值；缺 count 且整页满 → `20+`；否则占位 `—`。
 * 可证伪：把 todoCardValue 改回 `total ?? rows.length`（或直接显示页长）→ 用例①红。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  todosEnvelope: {} as Record<string, unknown>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      if (path.includes('/task/list/my/paging/')) return H.todosEnvelope
      if (path.includes('/message/assemble/communicate/message/inbox/paging/')) return { data: [], type: 'success' }
      if (path.includes('/message/assemble/communicate/message/inbox/unread/count')) return { data: { count: 3 }, type: 'success' }
      return { data: {}, type: 'success' }
    }),
    post: vi.fn(async (path: string) => {
      if (path.includes('/work/list/my/paging/')) return { data: { data: [] }, count: 0, type: 'success' }
      if (path.includes('/document/filter/list/')) return { data: [], type: 'success' }
      return { data: [], type: 'success' }
    }),
    put: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
  },
  useSession: () => ({ state: { user: { name: '员工', roles: [] } } }),
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { user: { name: '员工', roles: [] } } }),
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
    return { data, error, isLoading, isError, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

async function mountView() {
  const { default: View } = await import('./WorkbenchToday.vue')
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

function todoCardText(host: HTMLElement): string {
  return (host.querySelector('[data-testid="today-card-todo"] .today-card-value')?.textContent ?? '').trim()
}

describe('t423 M-1 待办卡计数', () => {
  beforeEach(() => {
    H.todosEnvelope = {}
  })

  it('①信封缺 count 且整页满（20 条）→ 显示 20+，不得冒充精确的 20', async () => {
    H.todosEnvelope = { data: Array.from({ length: 20 }, (_, i) => ({ id: `t-${i}` })), type: 'success' }
    const { host, app } = await mountView()
    expect(todoCardText(host)).toBe('20+')
    app.unmount()
    host.remove()
  })

  it('②信封缺 count 且不足一页 → 占位「—」，不猜总数', async () => {
    H.todosEnvelope = { data: [{ id: 't-1' }, { id: 't-2' }, { id: 't-3' }], type: 'success' }
    const { host, app } = await mountView()
    expect(todoCardText(host)).toBe('—')
    app.unmount()
    host.remove()
  })

  it('③信封带 count → 用真实总数', async () => {
    H.todosEnvelope = { data: Array.from({ length: 20 }, (_, i) => ({ id: `t-${i}` })), count: 57, type: 'success' }
    const { host, app } = await mountView()
    expect(todoCardText(host)).toBe('57')
    app.unmount()
    host.remove()
  })
})
