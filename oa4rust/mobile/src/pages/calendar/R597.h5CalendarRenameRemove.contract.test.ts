// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const CALENDAR = readFileSync(fileURLToPath(new URL('./calendar.vue', import.meta.url)), 'utf8')
const SERVICES = readFileSync(fileURLToPath(new URL('../../services/index.ts', import.meta.url)), 'utf8')

const CONFIRM_CONTENT = '不再出现在「我的日历」里'

function calendarApiSlice(source: string): string {
  const start = source.indexOf('export const calendarApi = {')
  const end = source.indexOf('\n}', start)
  return start >= 0 && end > start ? source.slice(start, end) : ''
}

function removeBody(source: string): string {
  const fn = source.indexOf('async function removeCalendar')
  return fn >= 0 ? source.slice(fn, source.indexOf('\n}', fn)) : ''
}

function submitBody(source: string): string {
  const fn = source.indexOf('async function submitRename')
  return fn >= 0 ? source.slice(fn, source.indexOf('\n}', fn)) : ''
}

function hasUpdateEndpoint(source: string): boolean {
  return /rename: \(calendarId: string, name: string\) => mapi\.post<CalendarRow>\('\/calendar\/calendar\/update', \{ id: calendarId, name \}\)/.test(
    source,
  )
}

function hasRemoveEndpoint(source: string): boolean {
  return /remove: \(calendarId: string\) => mapi\.post<CalendarRow>\('\/calendar\/calendar\/remove', \{ id: calendarId \}\)/.test(
    source,
  )
}

function hasDeleteConfirm(source: string): boolean {
  const body = removeBody(source)
  const guard = body.indexOf('if (!id || removingCalendar.value) return')
  const modal = body.indexOf('uni.showModal({')
  const content = body.indexOf(CONFIRM_CONTENT)
  const bail = body.indexOf('if (!confirmed) return')
  const call = body.indexOf('await calendarApi.remove(id)')
  return guard >= 0 && modal > guard && content > modal && bail > content && call > bail
}

function hasEmptyNameGuard(source: string): boolean {
  const body = submitBody(source)
  const guard = body.indexOf('if (!name) {')
  const toast = body.indexOf('日历名称不能为空')
  const call = body.indexOf('await calendarApi.rename(id, name)')
  return guard >= 0 && toast > guard && call > toast
}

function refreshesAfterRemove(source: string): boolean {
  const body = removeBody(source)
  const call = body.indexOf('await calendarApi.remove(id)')
  return call >= 0 && body.indexOf('void load()', call) > call
}

function mutate(source: string, from: string, to: string): string {
  expect(source).toContain(from)
  return source.replace(from, to)
}

function cut(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  const b = source.indexOf(end, a)
  expect(a).toBeGreaterThan(-1)
  expect(b).toBeGreaterThan(a)
  return source.slice(0, a) + source.slice(b)
}

describe('R597 H5 日历改名/删除', () => {
  it('门面只追加了 calendar crate 的 update/remove 两条真端点', () => {
    const api = calendarApiSlice(SERVICES)
    expect(hasUpdateEndpoint(api)).toBe(true)
    expect(hasRemoveEndpoint(api)).toBe(true)
    expect(api).not.toContain('/calendar/core/entity/calendar/remove')
  })

  it('只有自己建的日历才渲染改名/删除动作', () => {
    expect(CALENDAR).toMatch(/v-if="isOwnCalendar\(c\)"[\s\S]{0,600}?@tap="toggleRename\(c\)"/)
    expect(CALENDAR).toMatch(/v-if="isOwnCalendar\(c\)"[\s\S]{0,600}?@tap="removeCalendar\(c\)"/)
    expect(CALENDAR).toContain('owner === String(session.user?.unique ?? \'\')')
  })

  it('删除先二次确认，文案写清后果，确认后才请求', () => {
    expect(hasDeleteConfirm(CALENDAR)).toBe(true)
    expect(removeBody(CALENDAR)).toContain("title: '删除日历'")
  })

  it('空名称被拦截并提示，且不会发请求', () => {
    expect(hasEmptyNameGuard(CALENDAR)).toBe(true)
  })

  it('改名成功重置状态并刷新，删除成功清空被删的选中日历', () => {
    expect(CALENDAR).toMatch(/title: '日历已改名'[\s\S]{0,160}?cancelRename\(\)[\s\S]{0,160}?void load\(\)/)
    expect(CALENDAR).toMatch(/if \(form\.value\.calendarId === id\) form\.value\.calendarId = ''/)
  })

  it('删除有并发守卫，且成功后刷新服务器权威列表', () => {
    const body = removeBody(CALENDAR)
    expect(CALENDAR).toContain('const removingCalendar = ref(false)')
    expect(body.indexOf('removingCalendar.value = true')).toBeGreaterThan(-1)
    expect(body.indexOf('removingCalendar.value = true')).toBeLessThan(body.indexOf('uni.showModal({'))
    expect(refreshesAfterRemove(CALENDAR)).toBe(true)
  })

  it('反证①：remove 端点写错（走控制面 core entity）必须失守', () => {
    const broken = mutate(SERVICES, "'/calendar/calendar/remove'", "'/calendar/core/entity/calendar/remove'")
    expect(hasRemoveEndpoint(calendarApiSlice(broken))).toBe(false)
    expect(hasUpdateEndpoint(calendarApiSlice(broken))).toBe(true)
  })

  it('反证②：去掉删除前的 showModal 确认必须失守', () => {
    const body = removeBody(CALENDAR)
    expect(body.length).toBeGreaterThan(0)
    const broken = CALENDAR.replace(body, cut(body, 'const confirmed = await new Promise', 'if (!confirmed) return'))
    expect(broken).not.toBe(CALENDAR)
    expect(hasDeleteConfirm(broken)).toBe(false)
  })

  it('反证③：去掉空名称拦截必须失守', () => {
    const body = submitBody(CALENDAR)
    expect(body.length).toBeGreaterThan(0)
    const broken = CALENDAR.replace(body, cut(body, 'if (!name) {', 'renameBusy.value = true'))
    expect(broken).not.toBe(CALENDAR)
    expect(hasEmptyNameGuard(broken)).toBe(false)
  })

  it('反证④：删除成功不刷新列表必须失守', () => {
    const broken = mutate(
      CALENDAR,
      "if (form.value.calendarId === id) form.value.calendarId = ''\n    void load()",
      "if (form.value.calendarId === id) form.value.calendarId = ''",
    )
    expect(refreshesAfterRemove(broken)).toBe(false)
  })

  it('反证⑤：动作不再按属主过滤必须失守', () => {
    const broken = mutate(CALENDAR, 'v-if="isOwnCalendar(c)"', 'v-if="true"')
    expect(broken).not.toMatch(/v-if="isOwnCalendar\(c\)"[\s\S]{0,600}?@tap="toggleRename\(c\)"/)
  })
})
