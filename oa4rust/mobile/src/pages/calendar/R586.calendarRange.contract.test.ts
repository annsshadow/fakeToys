// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * #586 共享日历事件列表区间/续页契约回归（RED→GREEN）。
 * 后端 EventListQuery（calendar/src/lib.rs）反序列化 start_time/end_time/page/size，
 * 前端门面接受 camelCase 选项并编码为后端同名字段；无选项时保持历史 URL 形状。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mapiCalls: string[] = []

vi.mock('../../services/http', () => ({
  getApiBase: () => '',
  mapi: {
    get: (path: string) => { mapiCalls.push(path); return Promise.resolve({ data: [] }) },
  },
}))

const ROOT = resolve(import.meta.dirname, '../../../..')
const BACKEND_QUERY = readFileSync(resolve(ROOT, 'backend/crates/calendar/src/lib.rs'), 'utf8')
const FACADE_SRC = readFileSync(resolve(ROOT, 'frontend/packages/apis/src/domainFacades.ts'), 'utf8')

/** 直接执行桌面门面真实源码片段，避免把 desktop 的 @oa4rust/sdk 依赖引入 mobile tsconfig。 */
function loadFacadeListEvents(): { listEvents: (id: string, q?: Record<string, unknown>) => Promise<unknown>; calls: string[] } {
  const helperStart = FACADE_SRC.indexOf('function calendarEventListQuery(')
  const svcStart = FACADE_SRC.indexOf('export const calendarService = {')
  const listStart = FACADE_SRC.indexOf('  listEvents:', svcStart)
  const listEnd = FACADE_SRC.indexOf('  createEvent:', listStart)
  if (helperStart < 0 || svcStart < 0 || listStart < 0 || listEnd < 0) {
    throw new Error('未找到日历门面区间实现')
  }
  const helper = FACADE_SRC.slice(helperStart, svcStart)
    .replace('query?: CalendarEventListQuery', 'query')
    .replace('): string {', ') {')
  const listEvents = FACADE_SRC.slice(listStart, listEnd)
    .replace('(calendarId: string, query?: CalendarEventListQuery)', '(calendarId, query)')
  const calls: string[] = []
  const src = helper + '\n'    + "const api = { get: (p) => { calls.push(p); return Promise.resolve({ data: [] }) } }\n"    + 'const guardEnvelope = (p) => p\n'    + 'const calendarService = {\n' + listEvents + '}\n'    + 'return calendarService.listEvents'
  const fn = new Function('calls', src)
  return { listEvents: fn(calls), calls }
}

describe('#586 共享日历门面区间与续页契约', () => {
  beforeEach(() => { mapiCalls.length = 0 })

  it('后端 EventListQuery 字段与门面编码键一致（snake_case 真源）', () => {
    const struct = BACKEND_QUERY.slice(BACKEND_QUERY.indexOf('pub struct EventListQuery {'), BACKEND_QUERY.indexOf('pub async fn event_list'))
    expect(struct).toContain('pub start_time: Option<String>')
    expect(struct).toContain('pub end_time: Option<String>')
    expect(struct).toContain('pub page: Option<i64>')
    expect(struct).toContain('pub size: Option<i64>')
  })

  it('calendarService.listEvents 默认调用保持历史路径（向后兼容）', async () => {
    const { listEvents, calls } = loadFacadeListEvents()
    await listEvents('cal/1')
    expect(calls).toEqual(['/calendar/event/list/cal%2F1'])
  })

  it('传入 startTime/endTime/page/size 时按后端字段名编码查询串', async () => {
    const { listEvents, calls } = loadFacadeListEvents()
    await listEvents('cal-1', {
      startTime: '2026-12-01T00:00',
      endTime: '2026-12-31T23:59',
      page: 2,
      size: 100,
    })
    expect(calls).toEqual([
      '/calendar/event/list/cal-1?start_time=2026-12-01T00%3A00&end_time=2026-12-31T23%3A59&page=2&size=100',
    ])
  })

  it('部分参数只编码已提供字段，并兼容空格分隔时间', async () => {
    const { listEvents, calls } = loadFacadeListEvents()
    await listEvents('cal-1', { startTime: '2026-12-01 00:00', page: 1 })
    expect(calls).toEqual(['/calendar/event/list/cal-1?start_time=2026-12-01+00%3A00&page=1'])
    calls.length = 0
    await listEvents('cal-1', { size: 50 })
    expect(calls).toEqual(['/calendar/event/list/cal-1?size=50'])
  })

  it('mobile calendarApi.coreEventList 透传相同查询参数且默认兼容', async () => {
    const { calendarApi } = await import('../../services/index.ts')
    await calendarApi.coreEventList('cal-1')
    expect(mapiCalls).toEqual(['/calendar/event/list/cal-1'])
    await calendarApi.coreEventList('cal-1', {
      startTime: '2026-12-01T00:00',
      endTime: '2026-12-31T23:59',
      page: 2,
      size: 100,
    })
    expect(mapiCalls[1]).toBe('/calendar/event/list/cal-1?start_time=2026-12-01T00%3A00&end_time=2026-12-31T23%3A59&page=2&size=100')
  })
})
