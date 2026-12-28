// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R541（t170）日历事件时间可读性契约（行为版，t725）。
 *
 * 原文件是对 CalendarApp.vue 的源码文本断言。本版改为真挂载 CalendarApp + mock
 * @oa4rust/sdk 传输层与 @tanstack/vue-query，断言真实渲染出的 .event-time：
 *  - 两处 .event-time（当日日程 / 日程管理）的起止时间都经过 formatBusinessDateTime；
 *  - legacy /calendar/event/list 的 snake_case 行由真实 loadCalEvents 归一并渲染；
 *  - 三种真机历史格式统一为 YYYY-MM-DD HH:mm，脏值回落原串且不出现 Invalid Date。
 * 原「变异反证」⑧–⑪ 是内置 mutate 元测试，已删除：反证改由外部注入证明承担
 * （改坏 CalendarApp.vue 的插值 → 精确红 → 还原 SHA 一致，见 note 115）。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

/** 真机取到的三种真实历史格式（含 1 行带秒、1 行 ISO-T、1 行空格分钟）。 */
const REAL_INPUTS = ['2026-11-21T15:01', '2026-11-23 10:00:00', '2026-11-21 12:22']
const EXPECTED: Record<string, string> = {
  '2026-11-21T15:01': '2026-11-21 15:01',
  '2026-11-23 10:00:00': '2026-11-23 10:00',
  '2026-11-21 12:22': '2026-11-21 12:22',
}
/** 真实 legacy 响应行（浏览器内实测原文，snake_case，无 serde rename）。 */
const LEGACY_ROW = {
  id: '254a5d58-0000-4000-8000-000000000001',
  calendar_id: 'c14da716-0000-4000-8000-000000000002',
  title: '队长巡屏-日历闭环-1797',
  content: null,
  location: null,
  start_time: '2026-12-15T09:00',
  end_time: '2026-12-15T10:00',
  all_day: false,
  visibility: 'PUBLIC',
  status: 'OPEN',
  createor: 'admin',
}

const H = vi.hoisted(() => ({
  calls: [] as Array<{ method: string; path: string; body?: unknown }>,
  myCals: [] as Record<string, unknown>[],
  calEvents: [] as Record<string, unknown>[],
  monthEvents: [] as Record<string, unknown>[],
  messages: [] as Record<string, unknown>[],
}))

const okEnvelope = (data: unknown) => ({ type: 'success', data })

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: (path: string) => {
      H.calls.push({ method: 'get', path })
      if (path === '/calendar/calendar/list/my') return Promise.resolve(okEnvelope({ my_calendars: H.myCals }))
      if (path === '/calendar_assemble_control/message/list') return Promise.resolve(okEnvelope(H.messages))
      if (path === '/calendar/calendar/cal-1') return Promise.resolve(okEnvelope({ id: 'cal-1', name: '工作日历' }))
      if (path === '/calendar/event/list/cal-1') return Promise.resolve(okEnvelope(H.calEvents))
      return Promise.resolve(okEnvelope(null))
    },
    post: (path: string, body?: unknown) => {
      H.calls.push({ method: 'post', path, body })
      return Promise.resolve(okEnvelope({}))
    },
    put: (path: string, body?: unknown) => {
      H.calls.push({ method: 'put', path, body })
      return Promise.resolve(okEnvelope({}))
    },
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
  const { default: ListLoadError } = await import('./ListLoadError.vue')
  app.component('ListLoadError', ListLoadError)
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

/** 打开当月某一天的「当日日程」面板（其他月份格子不可选）。 */
function dayCell(host: HTMLElement, day: number): Element | null {
  const cells = Array.from(host.querySelectorAll('.day-cell')).filter((c) => !c.classList.contains('otherMonth'))
  return cells.find((c) => c.querySelector('.day-num')?.textContent?.trim() === String(day)) ?? null
}

function times(scope: ParentNode): string[] {
  return Array.from(scope.querySelectorAll('.event-time'), (e) => e.textContent?.trim() ?? '')
}

beforeEach(() => {
  H.calls.length = 0
  H.myCals = [{ id: 'cal-1', name: '工作日历' }]
  H.calEvents = []
  H.messages = []
  document.body.innerHTML = ''
})

describe('R541 日历事件时间可读：正向（行为）', () => {
  it('①两处 .event-time 都渲染格式化后的起止时间，不再直出字段', async () => {
    H.calEvents = [
      LEGACY_ROW,
      { id: 'e1', title: '月视图日程', start_time: '2026-12-15T09:00', end_time: '2026-12-15T10:00' },
    ]
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))
    await click(dayCell(host, 15))
    await flush()

    const day = times(host.querySelector('[data-testid="calendar-day-events"]')!)
    const manager = times(host.querySelector('[data-testid="calendar-event-manager"]')!)
    for (const text of [...day, ...manager]) {
      expect(text).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2} - \d{4}-\d{2}-\d{2} \d{2}:\d{2}/)
      expect(text).not.toContain('T')
    }
    expect(day).toHaveLength(2)
    expect(manager).toHaveLength(2)
    unmount()
  })

  it('②三种真实输入都渲染为 YYYY-MM-DD HH:mm（无 T、无秒、无微秒）', async () => {
    H.calEvents = REAL_INPUTS.map((t, i) => ({ id: 'r' + i, title: 't' + i, start_time: t, end_time: t }))
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))

    const manager = times(host.querySelector('[data-testid="calendar-event-manager"]')!)
    for (const input of REAL_INPUTS) {
      const text = `${EXPECTED[input]} - ${EXPECTED[input]}`
      expect(manager, input).toContain(text)
      expect(text, input).not.toMatch(/:\d{2}:\d{2}/)
      expect(text, input).not.toMatch(/\.\d+/)
    }
    unmount()
  })

  it('③脏值回落原串且不抛错，绝不出现 Invalid Date', async () => {
    const dirty = ['s', 'not-a-date', '2026-02-30 10:00']
    H.calEvents = dirty.map((t, i) => ({ id: 'd' + i, title: 'd' + i, start_time: t, end_time: t }))
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))

    const manager = times(host.querySelector('[data-testid="calendar-event-manager"]')!)
    for (const t of dirty) {
      expect(manager).toContain(`${t} - ${t}`)
    }
    expect(manager.join('\n')).not.toContain('Invalid Date')
    unmount()
  })

  it('④起止仍用「 - 」连接，地点片段照常渲染', async () => {
    H.calEvents = [{ id: 'r1', title: '带地点', start_time: '2026-12-15T09:00', end_time: '2026-12-15T10:00', location: '3F 会议室' }]
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))

    expect(times(host.querySelector('[data-testid="calendar-event-manager"]')!)).toEqual([
      '2026-12-15 09:00 - 2026-12-15 10:00 · 📍3F 会议室',
    ])
    unmount()
  })

  it('⑤真实 legacy snake_case 行经归一并渲染出起止时间', async () => {
    H.calEvents = [LEGACY_ROW]
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))

    const manager = host.querySelector('[data-testid="calendar-event-manager"]')!
    expect(times(manager)).toEqual(['2026-12-15 09:00 - 2026-12-15 10:00'])
    expect(manager.querySelector('.event-title')?.textContent?.trim()).toBe(LEGACY_ROW.title)
    unmount()
  })

  it('⑥camelCase 行仍可用（归一不吞已有键）', async () => {
    H.calEvents = [{ id: 'x', title: 'camel', startTime: '2026-11-21 12:22', endTime: '2026-11-21 13:22' }]
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))

    expect(times(host.querySelector('[data-testid="calendar-event-manager"]')!)).toEqual([
      '2026-11-21 12:22 - 2026-11-21 13:22',
    ])
    unmount()
  })

  it('⑦事件列表来自真实 /calendar/event/list 端点，legacy 行在 loadCalEvents 内完成归一', async () => {
    H.calEvents = [LEGACY_ROW]
    const { host, unmount } = await mountApp()
    await click(host.querySelector('.cal-chip'))

    expect(H.calls.filter((c) => c.path === '/calendar/event/list/cal-1')).toHaveLength(1)
    expect(times(host.querySelector('[data-testid="calendar-event-manager"]')!)[0]).toContain('2026-12-15 09:00')
    unmount()
  })
})
