// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/** #653 文档详情审核轨迹：显示服务端总数并支持翻页查看第 21 条。 */
import { createApp, nextTick, ref, unref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  audits: [] as string[],
  docId: 'doc-1',
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      if (path.includes('/review/audit')) {
        H.audits.push(path)
        const m = /page=(\d+)/.exec(path)
        const page = Number(m?.[1] ?? 1)
        const rows = page === 1
          ? Array.from({ length: 20 }, (_, i) => ({ id: 'a-' + (i + 1), action: 'publish', opinion: '意见 ' + (i + 1) }))
          : [{ id: 'a-21', action: 'cancel', opinion: '最早一条意见 21' }]
        return { type: 'success', data: rows, count: 21, size: 20 }
      }
      return { type: 'success', data: { id: H.docId, title: '文档', status: 'draft', content: '正文' } }
    }),
    post: vi.fn(async () => ({ type: 'success', data: {} })),
    put: vi.fn(async () => ({ type: 'success', data: {} })),
    delete: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
  useSession: () => ({ state: { user: { unique: 'u1', roles: ['admin'] } } }),
}))
vi.mock('vue-router', () => ({ useRoute: () => ({ params: { id: H.docId }, query: { source: 'document' } }) }))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const keyOf = () => JSON.stringify(unref(opts.queryKey))
    const run = async () => {
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e }
      finally { isLoading.value = false }
    }
    watch([keyOf, () => opts.enabled === undefined ? true : !!unref(opts.enabled)], () => { void run() }, { immediate: true })
    return { data, error, isLoading, isError: ref(false), refetch: () => run() }
  },
}))

async function settle(): Promise<void> { for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() } }

let app: ReturnType<typeof createApp> | null = null
let host: HTMLElement | null = null
async function mount(): Promise<HTMLElement> {
  const { default: View } = await import('./ContentDetailView.vue')
  host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => (slots.default?.()) } })
  app.mount(host)
  await settle()
  return host
}
beforeEach(() => { H.audits = []; H.docId = 'doc-1'; document.body.innerHTML = '' })
afterEach(() => { app?.unmount(); app = null; host?.remove(); host = null })

describe('ContentDetailView #653 审核轨迹分页', () => {
  it('显示服务端总数 21 并可翻页看到最早一条意见', async () => {
    const host = await mount()
    expect(host.querySelector('[data-testid="review-audit-trail"] .o2-panel-head__meta')?.textContent).toContain('21 条记录')
    expect(H.audits.some((p) => p.includes('page=1'))).toBe(true)
    expect(host.textContent).not.toContain('最早一条意见 21')
    const next = (Array.from(host.querySelectorAll('.audit-section button')).find((b) => b.textContent?.trim() === '下一页') as HTMLButtonElement)
    expect(next).toBeTruthy()
    next.click()
    await settle()
    expect(H.audits.some((p) => p.includes('page=2')), '未请求第 2 页').toBe(true)
    expect(host.textContent).toContain('最早一条意见 21')
  })
})
