// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t402「我发起的」计数来源契约。
 *
 * 缺陷：`workbenchService.countStarted()` 打 `/work/count/currentperson`，但后端
 * `/work/count/{credential}` 把 credential 当 `xcreatorPerson` 直接进 SQL
 * （oa4rust/backend/crates/processplatform_assemble_surface/src/work.rs:32-46），
 * 于是该卡片恒为 0（除非真有人叫 currentperson），且不报错、静默显示假数字。
 *
 * 修法：改用我发起的 work 分页端点的 legacy 信封 `count`（approvalTaskService.listStarted）。
 * 可证伪：把视图改回 countStarted → 卡片显示 0 且本用例两条断言都红。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string }>,
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path.endsWith('/work/count/currentperson')) return { data: { count: 0 } }
      return { data: {} }
    }),
    post: vi.fn(async (path: string) => {
      H.calls.push({ method: 'post', path })
      if (path.includes('/work/list/my/paging/')) {
        return { data: { data: [] }, count: 7, type: 'success' }
      }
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

beforeEach(() => {
  H.calls.length = 0
})

describe('t402「我发起的」计数来源', () => {
  it('读我发起的 work 分页信封 count，不读 /work/count/currentperson', async () => {
    const { host, app } = await mountView()
    const card = host.querySelector('[data-testid="today-card-started"] .today-card-value')
    expect(card, '我发起的卡片缺失').not.toBeNull()
    expect(card?.textContent ?? '', '计数必须来自真实总数 7').toContain('7')
    const paths = H.calls.map((c) => `${c.method} ${c.path}`)
    expect(paths, '必须调用我发起的 work 分页端点').toContain(
      'post /processplatform/assemble/surface/work/list/my/paging/1/size/20',
    )
    expect(
      paths.some((p) => p.includes('/work/count/currentperson')),
      '不得再调用语义错误的 /work/count/currentperson',
    ).toBe(false)
    app.unmount()
    host.remove()
  })
})
