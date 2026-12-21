// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t991 表单提交交互：新建日程的 busy 守卫必须在**校验失败**时释放。
 *
 * 修前 createEvent() 先 `creatingEvent = true` 再校验标题/起止时间，校验失败直接
 * return（try/finally 尚未开始）→ 按钮 `:disabled="creatingEvent"` 永久禁用，
 * 本次会话内再也建不了日程。本测试真挂载 CalendarApp，用一个缺字段的提交触发
 * 校验失败，再补全字段提交，断言按钮可再次提交且请求恰好发出一次。
 */

import { describe, expect, it, vi } from 'vitest'
import { createApp, nextTick } from 'vue'

const H = vi.hoisted(() => ({ created: 0, errors: [] as string[] }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      if (path === '/calendar/calendar/list/my') {
        return Promise.resolve({ type: 'success', data: { my_calendars: [{ id: 'c1', name: '我的日历' }] } })
      }
      return Promise.resolve({ type: 'success', data: [] })
    },
    post: (path: string) => {
      if (path === '/calendar/event/create') H.created += 1
      return Promise.resolve({ type: 'success', data: {} })
    },
    put: () => Promise.resolve({ type: 'success', data: {} }),
    delete: () => Promise.resolve({ type: 'success', data: {} }),
    upload: () => Promise.resolve({ type: 'success', data: {} }),
  },
  useSession: () => ({ state: { user: { name: '管理员', roles: ['admin'] } } }),
}))

vi.mock('../utils/toast', () => ({
  toast: {
    success: () => {},
    info: () => {},
    error: (m: string) => {
      H.errors.push(String(m))
    },
  },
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
  return { host, app }
}

function setInput(el: HTMLInputElement, value: string): void {
  el.value = value
  el.dispatchEvent(new Event('input'))
}

describe('CalendarApp 新建日程表单（t991 提交守卫）', () => {
  it('校验失败后按钮不得永久禁用：补全字段后可再次提交并只发一次请求', async () => {
    H.created = 0
    H.errors = []
    const { host, app } = await mountCalendar()

    const chip = host.querySelector('.cal-chip') as HTMLButtonElement
    expect(chip, '应有可选日历').not.toBeNull()
    chip.click()
    await nextTick()

    const form = host.querySelector('[data-testid="calendar-event-form"]') as HTMLFormElement
    const btn = form.querySelector('button[type="submit"]') as HTMLButtonElement
    expect(btn).not.toBeNull()

    // 缺字段提交：必须提示，且守卫必须释放。
    form.dispatchEvent(new Event('submit', { cancelable: true }))
    await nextTick()
    expect(H.errors.length, '缺字段必须提示').toBeGreaterThan(0)
    expect(btn.disabled, '校验失败后按钮不得永久禁用').toBe(false)

    // 补全后再次提交：请求必须真的发出（修前这里被残留的 creatingEvent 挡住）。
    const inputs = form.querySelectorAll('input')
    setInput(inputs[0] as HTMLInputElement, '日程标题')
    setInput(inputs[1] as HTMLInputElement, '2026-12-21T10:00')
    setInput(inputs[2] as HTMLInputElement, '2026-12-21T11:00')
    await nextTick()
    form.dispatchEvent(new Event('submit', { cancelable: true }))
    await nextTick()
    await nextTick()
    expect(H.created, '补全字段后必须只发一次创建请求').toBe(1)

    app.unmount()
    host.remove()
  })
})
