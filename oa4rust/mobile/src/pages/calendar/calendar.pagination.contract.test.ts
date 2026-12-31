// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, './calendar.vue'), 'utf8')
const apiSrc = readFileSync(resolve(import.meta.dirname, '../../services/index.ts'), 'utf8')
function bodyBetween(startAnchor: string, endAnchor: string): string {
  const start = src.indexOf(startAnchor)
  const end = src.indexOf(endAnchor, start)
  if (start < 0 || end < 0) throw new Error('未找到区间 ' + startAnchor)
  return src.slice(start, end)
}

describe('移动日历分页回归：issue-585', () => {
  it('eventsFilter 按 page/size 循环拉全量，不只读首屏 data', async () => {
    const load = bodyBetween('async function load(): Promise<void>', 'onShow(')
    const fetchStart = load.indexOf('const fetchAllEvents = async (calendarId: unknown)')
    const fetchEnd = load.indexOf('// 并行拉取各日历事件', fetchStart)
    expect(fetchStart).toBeGreaterThan(-1)
    const fnSrc = load.slice(fetchStart, fetchEnd).trim().replace(/;$/, '')
      .replace(/: unknown/g, '').replace(/: Promise<EventRow\[\]>/g, '').replace(/: EventRow\[\]/g, '').replace(/: number/g, '').replace(/ as EventRow\[\]/g, '').replace(/ as any/g, '')
    const pages: any[] = []
    const calendarApi = {
      eventsFilter: async (payload: any) => {
        pages.push(payload)
        if (payload.page === 1) {
          const data = Array.from({ length: 100 }, (_, i) => ({ id: 'old-' + i, start_time: '2026-10-01 0' + (i % 9) + ':00' }))
          return { data, count: 101, size: 100 }
        }
        return { data: [{ id: 'today-1', start_time: '2026-12-01 09:00' }], count: 101, size: 100 }
      },
    }
    const Fn = Object.getPrototypeOf(() => {}).constructor
    const run = new Fn('calendarApi', fnSrc + '; return fetchAllEvents;')(calendarApi)
    const rows = await run('cal-1')
    expect(pages).toEqual([
      { calendarId: 'cal-1', page: 1, size: 100 },
      { calendarId: 'cal-1', page: 2, size: 100 },
    ])
    expect(rows).toHaveLength(101)
    expect(rows.some((r: any) => r.id === 'today-1')).toBe(true)
  });

  it('issue-579: calendarApi.create 默认写入非空 target 与 color，避免后端 panic', async () => {
    const createBlock = apiSrc.slice(apiSrc.indexOf('  create: (name: string'), apiSrc.indexOf('  /** 公开日历。 */'))
    expect(createBlock).toContain("'/calendar_assemble_control/calendar'")
    const callSrc = createBlock.slice(createBlock.indexOf('mapi.post<CalendarRow>'), createBlock.lastIndexOf(')') + 1)
      .replace('mapi.post<CalendarRow>', 'mapi.post')
    const Fn = Object.getPrototypeOf(async () => {}).constructor
    const create = new Fn('name', 'options', 'mapi', 'return ' + callSrc)
    let sent: Record<string, unknown> = {}
    const mapi = { post: async (_path: string, body: Record<string, unknown>) => { sent = body; return { data: body } } }
    await create('团队日历', undefined, mapi)
    expect(sent.name).toBe('团队日历')
    expect(sent.type).toBe('person')
    expect(typeof sent.target).toBe('string')
    expect(typeof sent.color).toBe('string')
    expect(String(sent.color)).toMatch(/^#[0-9a-fA-F]{6}$/)
    await create('自定义', { target: 'dept-1', color: '#123456' }, mapi)
    expect(sent.target).toBe('dept-1')
    expect(sent.color).toBe('#123456')
  });
});
