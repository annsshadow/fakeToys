// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * A 类页面业务化契约（行为版，t733）：工作日历默认视图必须是任务导向的
 * 日程管理界面，而不是把端点平铺成调试按钮。
 *
 * 原文件对 CalendarApp.vue 的 <template> 做源码文本断言；本版改为真挂载
 * CalendarApp + mock @oa4rust/sdk 传输层与 @tanstack/vue-query，断言真实渲染：
 *  - 业务区块（头部/范围 tab/月历网格/当日日程/日程管理）都可交互地出现；
 *  - 范围切换是真正的 tab，切换后请求对应的 my/public 端点并渲染对应日历；
 *  - 日程管理区有可提交的新建表单；
 *  - 没有端点调试按钮，R311 建日历入口保留且可展开表单。
 * 唯一保留的源码断言是「端点调试 handler 函数定义不存在」：死代码在 DOM 上不可观测
 * （不可行为化），保留它作为防止重新加回调试 handler 的回归守卫。
 *
 * 反证：把「公共日历」tab 的点击改成 loadCalendars('my') → ④ 精确红；
 * 只改引号/空白（data-testid='…'、role = "tablist"）→ 旧 needle 红、本行为断言绿。
 */
// @vitest-environment jsdom
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const here = dirname(fileURLToPath(import.meta.url))

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string }>,
  myCals: [] as Record<string, unknown>[],
  pubCals: [] as Record<string, unknown>[],
}))

const okEnvelope = (data: unknown) => ({ type: 'success', data })

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path === '/calendar/calendar/list/my') return Promise.resolve(okEnvelope({ my_calendars: H.myCals }))
      if (path === '/calendar/calendar/list/public') return Promise.resolve(okEnvelope(H.pubCals))
      if (path === '/calendar_assemble_control/message/list') return Promise.resolve(okEnvelope([]))
      return Promise.resolve(okEnvelope(null))
    },
    post: () => Promise.resolve(okEnvelope({})),
    put: () => Promise.resolve(okEnvelope([])),
  },
}))

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  return {
    useQuery: (opts: any) => {
      const data = ref<unknown>(null)
      void Promise.resolve().then(async () => {
        data.value = await opts.queryFn()
      })
      return { data, error: ref<unknown>(null), refetch: async () => {} }
    },
  }
})

async function flush(): Promise<void> {
  for (let i = 0; i < 3; i++) {
    await nextTick()
    await new Promise((r) => setTimeout(r, 0))
  }
}

async function mountApp(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: CalendarApp } = await import('./CalendarApp.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(CalendarApp)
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

async function click(el: Element | null): Promise<void> {
  if (!el) throw new Error('找不到要点击的元素')
  ;(el as HTMLElement).click()
  await flush()
}

/** 当月某一天的格子（其他月份格子不可选）。 */
function dayCell(host: HTMLElement, day: number): Element | null {
  const cells = Array.from(host.querySelectorAll('.day-cell')).filter((c) => !c.classList.contains('otherMonth'))
  return cells.find((c) => c.querySelector('.day-num')?.textContent?.trim() === String(day)) ?? null
}

beforeEach(() => {
  H.calls.length = 0
  H.myCals = [{ id: 'cal-1', name: '我的工作日历' }]
  H.pubCals = [{ id: 'cal-pub', name: '公共日历A' }]
  document.body.innerHTML = ''
})

describe('CalendarApp 业务视图契约（行为）', () => {
  it('①默认视图提供日历头部、范围切换、月历网格与日程业务区块', async () => {
    const { host, unmount } = await mountApp()
    expect(host.querySelector('[data-testid="calendar-header"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="calendar-scope-tabs"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="calendar-month-grid"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="calendar-day-events"]')).toBeNull()
    await click(dayCell(host, 15))
    expect(host.querySelector('[data-testid="calendar-day-events"]')).not.toBeNull()
    expect(host.querySelector('[data-testid="calendar-event-manager"]')).toBeNull()
    await click(host.querySelector('.cal-chip'))
    expect(host.querySelector('[data-testid="calendar-event-manager"]')).not.toBeNull()
    unmount()
  })

  it('②月历网格保留星期头与日期单元格', async () => {
    const { host, unmount } = await mountApp()
    expect(host.querySelector('.calendar-grid')).not.toBeNull()
    expect(host.querySelectorAll('.weekday-row .weekday')).toHaveLength(7)
    const cells = host.querySelectorAll('.days-grid .day-cell')
    expect(cells.length).toBeGreaterThanOrEqual(28)
    expect(cells.length % 7).toBe(0)
    for (const cell of Array.from(cells)) {
      expect(cell.querySelector('.day-num')?.textContent?.trim()).toMatch(/^\d+$/)
    }
    unmount()
  })

  it('③日程管理区有新建日程表单与当日日程列表', async () => {
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))
    const form = host.querySelector('[data-testid="calendar-event-form"]')
    expect(form).not.toBeNull()
    expect(form!.querySelectorAll('input[type="datetime-local"]')).toHaveLength(2)
    expect(form!.querySelector('button[type="submit"]')).not.toBeNull()
    await click(dayCell(host, 15))
    expect(host.querySelector('[data-testid="calendar-day-events"]')?.textContent).toContain('当日日程')
    unmount()
  })

  it('④日历范围切换为我的/公共日历 tab，切换后请求对应端点并渲染对应日历', async () => {
    const { host, unmount } = await mountApp()
    const tabs = Array.from(host.querySelectorAll('[data-testid="calendar-scope-tabs"] [role="tab"]'))
    expect(tabs.map((t) => t.textContent?.trim())).toEqual(['我的日历（1）', '公共日历（0）'])
    expect(H.calls.filter((c) => c.path === '/calendar/calendar/list/public')).toHaveLength(0)
    await click(tabs[1])
    expect(H.calls.filter((c) => c.path === '/calendar/calendar/list/public')).toHaveLength(1)
    expect(host.querySelector('.cal-chip')?.textContent?.trim()).toBe('公共日历A')
    unmount()
  })

  it('⑤默认视图不渲染端点调试按钮，但保留 R311 建日历业务入口', async () => {
    const { host, unmount } = await mountApp()
    for (const button of Array.from(host.querySelectorAll('button'))) {
      expect(button.textContent?.trim() ?? '').not.toMatch(/^\//)
    }
    const entry = host.querySelector('[data-testid="calendar-create-entry"]')
    expect(entry).not.toBeNull()
    expect(host.querySelector('[data-testid="calendar-create-form"]')).toBeNull()
    await click(entry)
    expect(host.querySelector('[data-testid="calendar-create-form"]')).not.toBeNull()
    unmount()
  })

  it('⑥端点调试 handler 已从源码删除（不可行为化：死代码在 DOM 上不可观测，保留为回归守卫）', () => {
    const source = readFileSync(resolve(here, 'CalendarApp.vue'), 'utf8')
    for (const handler of ['loadCalSettings', 'calWrite', 'calMore', 'loadCalCoreEntities']) {
      expect(source, '端点调试 handler 应已删除: ' + handler).not.toContain('function ' + handler + '(')
    }
  })
})
