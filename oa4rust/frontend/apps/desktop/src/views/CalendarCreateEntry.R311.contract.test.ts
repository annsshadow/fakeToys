// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R311：PC 日历页「+ 新建日历」入口打通 `/calendar/calendar/create`。
 *
 * t746：能行为化的都改为真挂载 CalendarApp 的行为断言（沿用 R508.calendarCreate 的 harness）：
 * 提交后写请求命中 `/calendar/calendar/create`（不是 core/entity 那条）、名称真的进请求体、
 * 成功后重新拉「我的日历」并选中新日历、`my_calendars` 信封真渲染、挂载期确实读我的日历。
 *
 * 删除并注明覆盖者：
 * - 「入口按钮存在 / 是 button / 有 testid」→ `R508.calendarCreate.behavior.test.ts`（点入口展开表单）。
 * - 「不再用 prompt、改表单」→ 同上（表单里至少两个可输入控件，且提交真发写请求）。
 *
 * 保留并写理由：`/calendar/event/create` 是日程写端点，行为化要先驱动日程表单，
 * 与本族（建日历）无关；它只是「读路径没被回退」的旁证，保留源码判据。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({
  calls: [] as Array<{ verb: string; path: string; body?: unknown }>,
  myCals: [] as Array<Record<string, unknown>>,
}))

vi.mock('@oa4rust/sdk', () => {
  const record = (verb: string) => async (path: string, body?: unknown) => {
    H.calls.push({ verb, path, body })
    if (verb === 'post' && path === '/calendar/calendar/create') {
      const payload = (body ?? {}) as { name?: string; color?: string }
      const created = { id: 'new-1', name: payload.name ?? '新日历', color: payload.color }
      H.myCals = [...H.myCals, created]
      return { type: 'success', data: created }
    }
    return { type: 'success', data: {} }
  }
  return {
    api: {
      get: async (path: string) => {
        H.calls.push({ verb: 'get', path })
        if (path === '/calendar/calendar/list/my') {
          return { type: 'success', data: { my_calendars: H.myCals } }
        }
        return { type: 'success', data: [], count: 0 }
      },
      post: record('post'),
      put: record('put'),
      delete: record('delete'),
      upload: async () => ({ type: 'success', data: {} }),
    },
    useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'], roleList: ['admin'] } } }),
  }
})

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: { queryFn: () => Promise<unknown> }) => {
    const data = { value: null as unknown }
    Promise.resolve()
      .then(() => opts.queryFn())
      .then((value) => {
        data.value = value
      })
      .catch(() => {})
    return { data, error: { value: null }, isLoading: { value: false }, isError: { value: false }, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

vi.mock('vue-router', () => ({
  useRoute: () => ({ query: {}, params: {} }),
  useRouter: () => ({ push: () => {} }),
}))

async function mountCalendar(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: View } = await import('./CalendarApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
  return { host, unmount: () => { app.unmount(); host.remove() } }
}

const createEntry = (host: HTMLElement): HTMLButtonElement =>
  host.querySelector('[data-testid="calendar-create-entry"]') as HTMLButtonElement
const createForm = (host: HTMLElement): HTMLFormElement =>
  host.querySelector('[data-testid="calendar-create-form"]') as HTMLFormElement

beforeEach(() => {
  H.calls = []
  H.myCals = []
  document.body.innerHTML = ''
})

describe('R311 PC 建日历入口（挂载行为）', () => {
  it('创建请求命中 /calendar/calendar/create（与列表同轨），成功后刷新并选中新日历', async () => {
    const { host, unmount } = await mountCalendar()
    try {
      createEntry(host).click()
      await nextTick()
      const nameInput = createForm(host).querySelector('input[aria-label="日历名称"]') as HTMLInputElement
      nameInput.value = '新日历甲'
      nameInput.dispatchEvent(new Event('input'))
      await nextTick()
      createForm(host).dispatchEvent(new Event('submit'))
      await new Promise((r) => setTimeout(r, 30))
      await nextTick()

      const writes = H.calls.filter((call) => call.verb === 'post').map((call) => call.path)
      expect(writes, '建日历请求没走 /calendar/calendar/create').toContain('/calendar/calendar/create')
      expect(writes, 'create 与 list 双轨混用').not.toContain('/calendar/core/entity/calendar/create')
      const createCall = H.calls.find((call) => call.verb === 'post' && call.path === '/calendar/calendar/create')
      expect((createCall?.body as { name?: string })?.name, '表单名称没进请求体').toBe('新日历甲')

      const listReads = H.calls.filter((call) => call.verb === 'get' && call.path === '/calendar/calendar/list/my')
      expect(listReads.length, '创建成功后没有重新拉我的日历').toBeGreaterThanOrEqual(2)

      const chip = Array.from(host.querySelectorAll('.cal-chip')).find((node) =>
        (node.textContent ?? '').includes('新日历甲'),
      ) as HTMLElement | undefined
      expect(chip, '新日历没出现在我的日历里').toBeTruthy()
      expect(chip?.className, '新日历没被自动选中').toContain('on')
    } finally {
      unmount()
    }
  })

  it('my_calendars 信封与数组归一化：列表真渲染服务端名字', async () => {
    H.myCals = [{ id: 'c1', name: '工作' }, { id: 'c2', name: '生活' }]
    const { host, unmount } = await mountCalendar()
    try {
      const text = host.textContent ?? ''
      expect(text, 'my_calendars 信封没被解析').toContain('工作')
      expect(text).toContain('生活')
    } finally {
      unmount()
    }
  })

  it('读路径不回退：挂载期确实 GET 我的日历列表', async () => {
    const { unmount } = await mountCalendar()
    try {
      expect(H.calls.some((call) => call.verb === 'get' && call.path === '/calendar/calendar/list/my')).toBe(true)
    } finally {
      unmount()
    }
  })

  it('（保留）日程写端点字面量仍在：行为化需驱动日程表单，与本族无关', () => {
    const src = readFileSync(resolve(import.meta.dirname, 'CalendarApp.vue'), 'utf8')
    expect(src, '日程写操作必须经 calendarService 门面').toContain('calendarService.createEvent(')
  })
})
