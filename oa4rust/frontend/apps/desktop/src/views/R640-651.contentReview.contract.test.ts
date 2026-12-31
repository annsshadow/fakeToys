// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #640 内容审核响应式分页/搜索/状态；#651 审核在途切换文档不得串台。
 */
import { createApp, nextTick, ref, unref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  posts: [] as Array<{ path: string; body: any }>,
  puts: [] as Array<{ path: string; body: any }>,
  resolvePut: null as ((v: unknown) => void) | null,
  rowsByPage: (page: number, status: string) => [
    { id: 'doc-' + page + '-' + status, title: '文档 ' + page + ' ' + status, status },
  ],
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    post: vi.fn(async (path: string, body: any = {}) => {
      H.posts.push({ path, body })
      const m = path.match(/\/document\/filter\/list\/(\d+)\/size\/(\d+)\/manager/)
      if (m) return { type: 'success', data: H.rowsByPage(Number(m[1]), String(body?.type ?? 'draft')), count: 110 }
      return { type: 'success', data: {} }
    }),
    put: vi.fn(async (path: string, body: any) => {
      H.puts.push({ path, body })
      if (path.includes('/review')) {
        await new Promise((resolve) => { H.resolvePut = resolve })
        return { type: 'success', data: {} }
      }
      return { type: 'success', data: {} }
    }),
    get: vi.fn(async () => ({ type: 'success', data: [] })),
    delete: vi.fn(async () => ({ type: 'success', data: {} })),
  },
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
  useSession: () => ({ state: { user: { unique: 'u1', roles: ['admin'] } } }),
}))
vi.mock('@oa4rust/sdk/vue', () => ({ useSession: () => ({ state: { user: { unique: 'u1', roles: ['admin'] } } }) }))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    const keyOf = () => JSON.stringify(unref(opts.queryKey))
    const run = async () => {
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null; isError.value = false }
      catch (e) { error.value = e; isError.value = true }
      finally { isLoading.value = false }
    }
    watch(keyOf, () => { void run() }, { immediate: true })
    return { data, error, isLoading, isError, refetch: () => run() }
  },
}))

async function settle(rounds = 60): Promise<void> { for (let i = 0; i < rounds; i++) { await Promise.resolve(); await nextTick() } }
function button(root: HTMLElement, label: string): HTMLButtonElement | null {
  return (Array.from(root.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === label) ?? null) as HTMLButtonElement | null
}
let app: ReturnType<typeof createApp> | null = null
let host: HTMLElement | null = null
async function mount(): Promise<HTMLElement> {
  const { default: View } = await import('./ContentReviewView.vue')
  host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => (slots.default?.()) } })
  app.mount(host)
  await settle()
  return host
}
beforeEach(() => { H.posts = []; H.puts = []; H.resolvePut = null; document.body.innerHTML = '' })
afterEach(() => { app?.unmount(); app = null; host?.remove(); host = null })

describe('ContentReviewView #640/#651', () => {
  it('#640 翻页、搜索、切换状态各自驱动新查询且渲染同条件行', async () => {
    const host = await mount()
    expect(H.posts.some((p) => p.path.includes('/list/1/size/50/manager'))).toBe(true)
    button(host, '下一页')!.click()
    await settle()
    expect(H.posts.some((p) => p.path.includes('/list/2/size/50/manager')), '翻页未重新请求').toBe(true)
    expect(host.textContent).toContain('文档 2 draft')
    const status = host.querySelector('#review-status') as HTMLSelectElement
    status.value = 'published'
    status.dispatchEvent(new Event('change', { bubbles: true }))
    await settle()
    expect(H.posts.some((p) => p.body?.type === 'published'), '状态变化未重新请求').toBe(true)
    const input = host.querySelector('#review-q') as HTMLInputElement
    input.value = '唯一标题'
    input.dispatchEvent(new Event('input', { bubbles: true }))
    await settle()
    button(host, '搜索')!.click()
    await settle()
    expect(H.posts.some((p) => p.body?.keyword === '唯一标题'), '搜索未重新请求').toBe(true)
  })

  it('#651 A 的延迟审核成功不清空 B 的意见或在 B 上显示 A 的成功文案', async () => {
    const host = await mount()
    const rows = host.querySelectorAll('[data-testid="content-review-row"]')
    expect(rows.length).toBeGreaterThan(0)
    ;(rows[0] as HTMLElement).click()
    await settle()
    const comment = host.querySelector('[data-testid="content-review-actions"] textarea') as HTMLTextAreaElement
    comment.value = 'A note'
    comment.dispatchEvent(new Event('input', { bubbles: true }))
    await settle()
    button(host, '通过')!.click()
    await settle()
    button(host, '确认执行')!.click()
    await settle()
    expect(H.puts.length).toBe(1)
    // 关闭 A 并选 B，填写 B 的意见。
    ;(host.querySelector('.o2-drawer-close') as HTMLButtonElement)?.click()
    await settle()
    ;(host.querySelectorAll('[data-testid="content-review-row"]')[0] as HTMLElement).click()
    await settle()
    const bComment = host.querySelector('[data-testid="content-review-actions"] textarea') as HTMLTextAreaElement
    bComment.value = 'B note'
    bComment.dispatchEvent(new Event('input', { bubbles: true }))
    await settle()
    // 释放 A 的延迟响应。
    H.resolvePut?.({ type: 'success', data: {} })
    await settle()
    expect((host.querySelector('[data-testid="content-review-actions"] textarea') as HTMLTextAreaElement).value, '旧请求不得清空 B 草稿').toBe('B note')
    expect(host.textContent).not.toContain('A note（已提交）')
  })
})
