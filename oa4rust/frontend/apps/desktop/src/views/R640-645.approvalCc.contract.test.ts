// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #642/#643/#644/#645 抄送我的：响应式分页键、待阅概览总数、标记已读缓存同步、待阅详情入口。
 */
import { createApp, h, nextTick, ref, unref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  gets: [] as string[],
  puts: [] as string[],
  invalidated: [] as string[],
  pendingCount: 41,
  doneCount: 1,
  pendingRows: (page: number, size: number) =>
    Array.from({ length: Math.min(size, Math.max(0, H.pendingCount - (page - 1) * size)) }, (_, i) => ({
      id: `read-${(page - 1) * size + i + 1}`,
      work: `work-${(page - 1) * size + i + 1}`,
      title: `待阅 ${(page - 1) * size + i + 1}`,
    })),
  doneRows: (page: number, size: number) =>
    Array.from({ length: Math.min(size, Math.max(0, H.doneCount - (page - 1) * size)) }, (_, i) => ({
      id: `done-${(page - 1) * size + i + 1}`,
      title: `已办 ${(page - 1) * size + i + 1}`,
    })),
}))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      H.gets.push(path)
      const m = path.match(/\/read\/list\/my\/paging\/(\d+)\/size\/(\d+)/)
      if (m) return { data: H.pendingRows(Number(m[1]), Number(m[2])), count: H.pendingCount }
      const d = path.match(/\/readcompleted\/list\/my\/paging\/(\d+)\/size\/(\d+)/)
      if (d) return { data: H.doneRows(Number(d[1]), Number(d[2])), count: H.doneCount }
      if (path.includes('/readcompleted/list/count/application')) return { data: [], count: H.doneCount }
      return { data: [], count: 0 }
    }),
    put: vi.fn(async (path: string) => {
      H.puts.push(path)
      H.pendingCount = Math.max(0, H.pendingCount - 1)
      H.doneCount += 1
      return { data: { value: true } }
    }),
    post: vi.fn(async () => ({ data: {} })),
    delete: vi.fn(async () => ({ data: {} })),
    upload: vi.fn(async () => ({ data: {} })),
  },
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
  useSession: () => ({ state: { user: { unique: 'u1', roles: ['admin'] } } }),
}))

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const isError = ref(false)
    const keyOf = () => JSON.stringify(unref(opts.queryKey))
    const enabledOf = () => opts.enabled === undefined ? true : !!unref(opts.enabled)
    const run = async () => {
      if (!enabledOf()) return
      isLoading.value = true
      try { data.value = await opts.queryFn(); error.value = null; isError.value = false }
      catch (e) { error.value = e; isError.value = true }
      finally { isLoading.value = false }
    }
    watch([keyOf, enabledOf], () => { void run() }, { immediate: true })
    return { data, error, isLoading, isError, refetch: () => run() }
  },
  useQueryClient: () => ({
    invalidateQueries: (o: any) => {
      H.invalidated.push(JSON.stringify(o.queryKey))
    },
  }),
}))

async function settle(): Promise<void> { for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() } }
function button(root: HTMLElement, label: string): HTMLButtonElement | null {
  return (Array.from(root.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === label) ?? null) as HTMLButtonElement | null
}

let app: ReturnType<typeof createApp> | null = null
let host: HTMLElement | null = null
async function mount(): Promise<HTMLElement> {
  const { default: View } = await import('./ApprovalCcView.vue')
  host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  await settle()
  return host
}
beforeEach(() => {
  H.gets = []; H.puts = []; H.invalidated = []
  H.pendingCount = 41; H.doneCount = 1
  document.body.innerHTML = ''
})
afterEach(() => { app?.unmount(); app = null; host?.remove(); host = null })

describe('抄送我的 #642-#645', () => {
  it('#642 翻页与更改页长驱动对应分页请求并显示同页记录', async () => {
    const host = await mount()
    expect(H.gets.some((p) => p.includes('/read/list/my/paging/1/size/20'))).toBe(true)
    button(host, '下一页')!.click()
    await settle()
    expect(H.gets.some((p) => p.includes('/read/list/my/paging/2/size/20')), '待阅翻页未重新请求').toBe(true)
    expect(host.querySelector('[data-testid="approval-cc-row"] .cc-id')?.textContent).toContain('read-21')
    const select = host.querySelector('.o2-pagination select') as HTMLSelectElement
    select.value = '50'
    select.dispatchEvent(new Event('change', { bubbles: true }))
    await settle()
    expect(H.gets.some((p) => p.includes('/read/list/my/paging/1/size/50')), '页长变化未重新请求').toBe(true)
  })

  it('#643 待阅概览总数固定为 pendingTotal，不随页签切换成已办总数', async () => {
    H.pendingCount = 2; H.doneCount = 1
    const host = await mount()
    expect(host.querySelector('.overview-section .o2-panel-head__meta')?.textContent).toContain('待阅 2 条')
    button(host, '抄送已办')!.click()
    await settle()
    expect(host.querySelector('.overview-section .o2-panel-head__meta')?.textContent, '切换到已办不得改变待阅概览').toContain('待阅 2 条')
    expect(host.querySelector('.list-section .o2-panel-head__meta')?.textContent).toContain('共 1 条')
  })

  it('#644 标记已读成功后同步失效待阅、已办及已办计数缓存', async () => {
    const host = await mount()
    button(host, '抄送已办')!.click()
    await settle()
    button(host, '待阅')!.click()
    await settle()
    button(host, '标记已读')!.click()
    await settle()
    expect(H.invalidated.some((k) => k.includes('cc-done')), '已办列表缓存未失效').toBe(true)
    expect(H.invalidated.some((k) => k.includes('cc-done-count')), '已办计数缓存未失效').toBe(true)
  })

  it('#645 待阅详情入口使用关联工作 ID 而非 x_read 阅读记录 ID', async () => {
    const host = await mount()
    const link = host.querySelector('[data-testid="approval-cc-row"] a.o2-cta-link') as HTMLAnchorElement
    expect(link.getAttribute('href')).not.toBe('/approval/detail/read-1')
    expect(link.getAttribute('href'), '应带关联工作 ID 与只读来源标记').toContain('work-1')
    expect(link.getAttribute('href')).toContain('source=cc-read')
  })
})
