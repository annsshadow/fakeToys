// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R324 考勤三处前端修复契约（行为版，t737）：
 *  - D1 明细双形态解包：数组 data + 顶层 count / {list,total} 信封 / 空信封；
 *  - D2 error 信封分支：HTTP 200 + type:error 必须 toast.error，不得弹成功；
 *  - R1 建删后刷新：createAttDetail / deleteDetail 成功后必须重取明细列表。
 *
 * 原文件从 AttendanceApp.vue 截代码块用 new Function 执行。本版真挂载
 * AttendanceApp + mock @oa4rust/sdk 传输层、@tanstack/vue-query、toast 与
 * 可访问 prompt，断言真实 DOM 与真实请求。
 * 反证：分页数改成恒 1 → D1 信封用例精确红；函数名加空格 → 旧锚点红。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body?: unknown }>,
  detail: {} as Record<string, unknown>,
  listCalls: 0,
  invalidations: [] as string[],
  promptAnswers: [] as string[],
  confirmResult: true,
  postResponses: {} as Record<string, unknown>,
  deleteResponse: { type: 'success' } as Record<string, unknown>,
  toast: { success: [] as string[], error: [] as string[] },
}))

const DETAIL_LIST = '/attendance/assemble/control/attendancedetail/filter/list?month='

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path.startsWith(DETAIL_LIST)) {
        H.listCalls++
        return Promise.resolve(H.detail)
      }
      if (path === '/attendance/appeal/list') return Promise.resolve({ data: [] })
      return Promise.resolve({ data: null })
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      return Promise.resolve(H.postResponses[path] ?? { type: 'success', data: {} })
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ method: 'put', path, body })
      return Promise.resolve({})
    },
    delete: (path: string) => {
      H.calls.push({ method: 'delete', path })
      return Promise.resolve(H.deleteResponse)
    },
  },
  ApiError: class ApiError extends Error {
    status = 0
    payload?: unknown
    constructor(message: string, status = 0, payload?: unknown) {
      super(message)
      this.status = status
      this.payload = payload
    }
  },
  extractErrorMessage: (payload: any) =>
    payload?.type === 'error' ? String(payload?.message ?? payload?.prompt ?? '') : '',
}))

vi.mock('@oa4rust/sdk/vue', () => ({
  useSession: () => ({ state: { value: { user: { unique: 'u-1' } } } }),
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: (m: string) => H.toast.success.push(String(m)),
    error: (m: string) => H.toast.error.push(String(m)),
  },
  confirmMsg: () => Promise.resolve(H.confirmResult),
}))

vi.mock('../utils/localPrompt', async () => {
  const { defineComponent, h } = await import('vue')
  return {
    LocalPromptHost: defineComponent({ name: 'LocalPromptHost', render: () => h('div') }),
    localPrompt: () => Promise.resolve(H.promptAnswers.shift() ?? ''),
  }
})

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  const fns = new Map<string, () => Promise<unknown>>()
  const datas = new Map<string, { value: unknown }>()
  const keyOf = (key: unknown[]) =>
    JSON.stringify(key.map((v) => (v && typeof v === 'object' && 'value' in (v as object) ? (v as { value: unknown }).value : v)))
  return {
    useQuery: (opts: { queryKey: unknown[]; queryFn: () => Promise<unknown> }) => {
      const key = keyOf(opts.queryKey)
      const data = ref<unknown>(null)
      fns.set(key, opts.queryFn)
      datas.set(key, data)
      void Promise.resolve().then(async () => {
        data.value = await opts.queryFn()
      })
      return { data, isFetching: ref(false), error: ref(null) }
    },
    useQueryClient: () => ({
      invalidateQueries: async ({ queryKey }: { queryKey: unknown[] }) => {
        const prefix = keyOf(queryKey)
        H.invalidations.push(prefix)
        // TanStack 部分前缀匹配：同一月份下的当前页与整月统计查询一并失效。
        for (const [key, fn] of fns) {
          if (key === prefix || key.startsWith(prefix.slice(0, -1) + ',')) {
            const data = datas.get(key)
            if (data) data.value = await fn()
          }
        }
      },
    }),
    useMutation: () => ({ mutate: () => {}, mutateAsync: async () => {} }),
  }
})

async function flush(): Promise<void> {
  for (let i = 0; i < 4; i++) {
    await nextTick()
    await new Promise((r) => setTimeout(r, 0))
  }
}

async function mountApp(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: AttendanceApp } = await import('./AttendanceApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(AttendanceApp)
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

function buttonWith(scope: ParentNode, text: string): HTMLButtonElement | null {
  return (
    (Array.from(scope.querySelectorAll('button')).find((b) => b.textContent?.includes(text)) as HTMLButtonElement) ?? null
  )
}

async function click(el: Element | null): Promise<void> {
  if (!el) throw new Error('找不到要点击的元素')
  ;(el as HTMLElement).click()
  await flush()
}

beforeEach(() => {
  H.calls.length = 0
  H.detail = {}
  H.listCalls = 0
  H.invalidations.length = 0
  H.promptAnswers = []
  H.confirmResult = true
  H.postResponses = {}
  H.deleteResponse = { type: 'success' }
  H.toast.success.length = 0
  H.toast.error.length = 0
  document.body.innerHTML = ''
})

describe('R324 考勤明细列表双形态解包契约（D1，行为）', () => {
  it('后端数组 data=[2条]+count=2 → 渲染 2 行、totalPages>=1', async () => {
    H.detail = { type: 'success', data: [{ id: 'a', personName: '甲', date: '2026-12-01' }, { id: 'b', personName: '乙', date: '2026-12-02' }], count: 2 }
    const { host, unmount } = await mountApp()
    expect(host.querySelectorAll('.tr[role="row"]')).toHaveLength(2)
    expect(host.querySelector('[data-testid="attendance-detail-total"]')?.textContent).toContain('当月共 2 条明细，分 1 页展示。')
    unmount()
  })

  it('{list,total} 信封 3条/total=45 → 渲染 3 行、分 3 页', async () => {
    H.detail = { type: 'success', data: { list: [{ id: '1' }, { id: '2' }, { id: '3' }], total: 45 } }
    const { host, unmount } = await mountApp()
    expect(host.querySelectorAll('.tr[role="row"]')).toHaveLength(3)
    expect(host.querySelector('.pgi')?.textContent?.trim()).toBe('第1/3页')
    unmount()
  })

  it('空信封归一为空数组且 totalPages>=1（无分页、显示空态）', async () => {
    H.detail = {}
    const { host, unmount } = await mountApp()
    expect(host.querySelectorAll('.tr[role="row"]')).toHaveLength(0)
    expect(host.querySelector('[data-testid="attendance-empty-cta"]')).not.toBeNull()
    expect(host.querySelector('.pagination')).toBeNull()
    unmount()
  })
})

describe('R324 考勤类型开关 error 信封分支契约（D2，行为）', () => {
  it('type:error 必须走 toast.error 且不走 toast.success', async () => {
    H.promptAnswers = ['X']
    H.postResponses['/attendance/assemble/control/attendancesetting/enable/type'] = { type: 'error', message: 'setting not found' }
    const { host, unmount } = await mountApp()
    await click(buttonWith(host, '启用/禁用考勤类型'))
    expect(H.toast.error.length).toBeGreaterThanOrEqual(1)
    expect(H.toast.error[0]).toContain('setting not found')
    expect(H.toast.success).toHaveLength(0)
    unmount()
  })

  it('type:success 必须走 toast.success 且不走 toast.error', async () => {
    H.promptAnswers = ['X']
    H.postResponses['/attendance/assemble/control/attendancesetting/enable/type'] = { type: 'success', data: { updated: 1 } }
    const { host, unmount } = await mountApp()
    await click(buttonWith(host, '启用/禁用考勤类型'))
    expect(H.toast.success.length).toBeGreaterThanOrEqual(1)
    expect(H.toast.error).toHaveLength(0)
    unmount()
  })
})

describe('R324 考勤建删后刷新契约（R1，行为）', () => {
  it('createAttDetail 成功后必须重取明细列表', async () => {
    H.promptAnswers = ['admin', '2026-11-21', 'normal']
    const { host, unmount } = await mountApp()
    const before = H.listCalls
    await click(buttonWith(host, '新建考勤明细'))
    // 双查询架构：当前页明细 + 整月统计（月统计按整月聚合，不取当前页）
    expect(H.listCalls).toBe(before + 2)
    const post = H.calls.find((c) => c.method === 'post' && c.path === '/attendance/assemble/control/attendancedetail')
    expect(post?.body).toEqual({ personId: 'admin', date: '2026-11-21', status: 'normal' })
    unmount()
  })

  it('deleteDetail 成功后必须重取明细列表', async () => {
    H.detail = { type: 'success', data: [{ id: 'd1', personName: '甲', date: '2026-12-01' }], count: 1 }
    const { host, unmount } = await mountApp()
    const before = H.listCalls
    await click(buttonWith(host.querySelector('.tr[role="row"]')!, '删除'))
    expect(H.listCalls).toBe(before + 2)
    expect(H.calls.some((c) => c.method === 'delete' && c.path === '/attendance/assemble/control/attendancedetail/d1')).toBe(true)
    unmount()
  })
})

describe('R324 写读链未回退（行为）', () => {
  it('真实交互期间观察到明细列表、类型开关、建明细与删明细四条端点', async () => {
    H.promptAnswers = ['X', 'admin', '2026-11-21', 'normal']
    H.detail = { type: 'success', data: [{ id: 'd1', personName: '甲', date: '2026-12-01' }], count: 1 }
    const { host, unmount } = await mountApp()
    await click(buttonWith(host, '启用/禁用考勤类型'))
    await click(buttonWith(host, '新建考勤明细'))
    await click(buttonWith(host.querySelector('.tr[role="row"]')!, '删除'))

    const paths = H.calls.map((c) => c.path)
    expect(paths.some((p) => p.startsWith(DETAIL_LIST))).toBe(true)
    expect(paths).toContain('/attendance/assemble/control/attendancesetting/enable/type')
    expect(paths).toContain('/attendance/assemble/control/attendancedetail')
    expect(paths).toContain('/attendance/assemble/control/attendancedetail/d1')
    unmount()
  })
})
