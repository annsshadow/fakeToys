// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t14 P0-2 催办行为级活断言：确认后必须真发 GET task/list + GET urge；
 * useQueryClient() 必须在 setup 顶层调用（回调内调用会抛 injection 错误）。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick, ref } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body?: unknown }>,
  invalidated: [] as unknown[][],
  works: [] as Record<string, unknown>[],
  tasks: [] as Record<string, unknown>[],
}))
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path.includes('/worklog/list/')) return Promise.resolve({ data: [{ id: 'event-1', action: '退回', content: '请补齐发票' }], type: 'success' })
      if (path.includes('/processplatform/service/processing/get/')) return Promise.resolve({ data: { tasks: H.tasks }, type: 'success', message: '' })
      if (path.includes('/work/list/my/paging/')) return Promise.resolve({ data: H.works, type: 'success', message: '' })
      if (path.includes('/approval')) return Promise.resolve({ data: H.works, type: 'success', message: '' })
      return Promise.resolve({ data: [], type: 'success', message: '' })
    },
    post: (path: string, body?: unknown) => { H.calls.push({ method: 'post', path, body }); return Promise.resolve({ data: path.includes('/work/list/my') ? H.works : { ok: true }, type: 'success', message: '' }) },
    put: (path: string, body?: unknown) => { H.calls.push({ method: 'put', path, body }); return Promise.resolve({ data: {}, type: 'success', message: '' }) },
    delete: (path: string) => { H.calls.push({ method: 'delete', path }); return Promise.resolve({ data: {} }) },
  },
}))
vi.mock('@tanstack/vue-query', () => {
  const cache = new Map<string, unknown>()
  return {
    useQueryClient: () => ({
      invalidateQueries: (opts: { queryKey?: unknown[] }) => { H.invalidated.push(opts.queryKey ?? []); return Promise.resolve() },
      getQueryData: (k: unknown[]) => cache.get(k.join('|')),
      setQueryData: (k: unknown[], v: unknown) => { cache.set(k.join('|'), v) },
    }),
    useQuery: (opts: any) => {
      const data = ref(null as unknown)
      const error = ref(null as unknown)
      const isLoading = ref(false)
      const isError = ref(false)
      Promise.resolve(opts.queryFn?.()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e })
      return { data, error, isLoading, isError, refetch: () => Promise.resolve() }
    },
  }
})

async function mountView() {
  const { default: View } = await import('./StartedWorkView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  for (let i = 0; i < 80; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
async function settle(host: HTMLElement, n = 160): Promise<void> { for (let i = 0; i < n; i++) { await Promise.resolve(); await nextTick() } }
function click(node: Element | null): void { (node as HTMLElement).dispatchEvent(new MouseEvent('click', { bubbles: true })) }

beforeEach(() => {
  H.calls.length = 0; H.invalidated.length = 0
  H.works = [{ id: 'work-9', title: '报销审批' }]
  H.tasks = [{ id: 'task-77', taskStatus: 'active', start_time: '2026-12-01 09:00:00' }] // 后端 get_process tasks 映射不含 work 字段
})

describe('t14 P0-2 催办：真发 GET get/{work} + GET urge，未确认前不显示成功', () => {
  it('①确认后真发 GET get/{work} 与 POST urge 且失效两 queryKey', async () => {
    const { host, app } = await mountView()
    const row = host.querySelector('[data-testid="started-work-row"]')
    expect(row, '发起事项行必须渲染').not.toBeNull()
    click(row!.querySelector('.work-title'))
    await settle(host)
    expect(host.textContent).toContain('请补齐发票')
    click(row!.querySelector('button[aria-label^="催办 "]'))
    await settle(host)
    const dialog = host.querySelector('.o2-dialog')
    expect(dialog, '确认弹窗必须打开').not.toBeNull()
    expect(host.textContent, '未确认前不得显示成功').not.toContain('服务端已确认催办')
    H.calls.length = 0
    click([...dialog!.querySelectorAll('button')].find((b) => b.textContent?.trim() === '确认催办')!)
    await settle(host, 240)
    const methods = H.calls.map((c) => c.method + ' ' + c.path)
    expect(methods.some((m) => m.startsWith('get /processplatform/service/processing/get/')), '必须按 work 解析当前任务节点：' + methods.join(' | ')).toBe(true)
    expect(methods.some((m) => /^get \/processplatform\/service\/processing\/task\/[^/]+\/urge$/.test(m)), '必须真实发出 urge GET：' + methods.join(' | ')).toBe(true)
    expect(host.textContent).toContain('服务端已确认催办')
    expect(H.invalidated.some((k) => k.join('|') === 'r9|approval|started')).toBe(true)
    expect(H.invalidated.some((k) => k.join('|') === 'r14|workbench|todo')).toBe(true)
    app.unmount(); host.remove()
  })

  it('②GET get/{work} 返回空：不发 POST urge，如实提示未找到任务节点', async () => {
    H.tasks = []
    const { host, app } = await mountView()
    click(host.querySelector('[data-testid="started-work-row"] button[aria-label^="催办 "]'))
    await settle(host)
    H.calls.length = 0
    click([...host.querySelectorAll('.o2-dialog button')].find((b) => b.textContent?.trim() === '确认催办')!)
    await settle(host, 200)
    expect(H.calls.some((c) => c.path?.endsWith('/urge')), '无任务节点不得催办').toBe(false)
    expect(host.textContent).toContain('未找到可催办的当前任务节点')
    expect(host.textContent).not.toContain('服务端已确认催办')
    app.unmount(); host.remove()
  })
})
