// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/** #679 草稿箱第 2 页删除：有余项保持页码，只有超出最后一页才回退。 */
import { createApp, nextTick, ref, unref, watch } from 'vue'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({ count: 40, gets: [] as string[], removes: 0 }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: vi.fn(async (path: string) => {
      H.gets.push(path)
      const m = /\/draft\/list\/my\/paging\/(\d+)\/size\/(\d+)/.exec(path)
      const page = Number(m?.[1] ?? 1)
      const size = Number(m?.[2] ?? 20)
      const len = Math.max(0, Math.min(size, H.count - (page - 1) * size))
      return { data: Array.from({ length: len }, (_, i) => ({ id: 'd-' + ((page - 1) * size + i + 1), title: '草稿 ' + ((page - 1) * size + i + 1) })), count: H.count }
    }),
    delete: vi.fn(async () => { H.removes += 1; H.count -= 1; return { data: { value: true } } }),
    post: vi.fn(async () => ({ data: {} })),
    put: vi.fn(async () => ({ data: {} })),
  },
  ApiError: class ApiError extends Error {},
  isRequestCancelled: () => false,
  useSession: () => ({ state: { user: null } }),
  extractErrorMessage: () => '',
}))
vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null as unknown)
    const error = ref(null as unknown)
    const isLoading = ref(false)
    const keyOf = () => JSON.stringify(unref(opts.queryKey))
    const run = async () => { isLoading.value = true; try { data.value = await opts.queryFn(); error.value = null } catch (e) { error.value = e } finally { isLoading.value = false } }
    watch(keyOf, () => { void run() }, { immediate: true })
    return { data, error, isLoading, isError: ref(false), refetch: () => run() }
  },
  useQueryClient: () => ({ invalidateQueries: () => Promise.resolve() }),
}))
vi.mock('vue-router', () => ({ useRouter: () => ({ push: () => Promise.resolve() }) }))

async function settle(): Promise<void> { for (let i = 0; i < 60; i++) { await Promise.resolve(); await nextTick() } }
function button(root: HTMLElement, label: string): HTMLButtonElement | null {
  return (Array.from(root.querySelectorAll('button')).find((b) => (b.textContent ?? '').trim() === label) ?? null) as HTMLButtonElement | null
}

let app: ReturnType<typeof createApp> | null = null
let host: HTMLElement | null = null
async function mount(): Promise<HTMLElement> {
  const { default: View } = await import('./DraftBoxView.vue')
  host = document.createElement('div')
  document.body.appendChild(host)
  app = createApp(View)
  app.mount(host)
  await settle()
  return host
}
async function deleteOnSecondPage(): Promise<HTMLElement> {
  const host = await mount()
  button(host, '下一页')!.click()
  await settle()
  button(host, '删除')!.click()
  await settle()
  button(host, '确认删除')!.click()
  await settle()
  return host
}
beforeEach(() => { H.gets = []; H.removes = 0; document.body.innerHTML = '' })
afterEach(() => { app?.unmount(); app = null; host?.remove(); host = null })

describe('DraftBoxView #679 删除后页码', () => {
  it('总数 40、第 2 页删一条仍有 19 条时保持第 2 页', async () => {
    H.count = 40
    await deleteOnSecondPage()
    expect(H.removes).toBe(1)
    expect(H.gets.some((p) => p.includes('/paging/2/size/20')), '应保持第 2 页').toBe(true)
    expect(H.gets.filter((p) => p.includes('/paging/1/size/20')).length, '不应跳回第 1 页').toBe(1)
  })

  it('总数 21、第 2 页唯一一条删除后回退到第 1 页', async () => {
    H.count = 21
    await deleteOnSecondPage()
    expect(H.gets.filter((p) => p.includes('/paging/1/size/20')).length, '超出最后一页应回退').toBe(2)
  })
})
