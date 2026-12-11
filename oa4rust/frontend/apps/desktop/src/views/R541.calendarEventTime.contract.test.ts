// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R541（t170）日历事件时间可读性契约：
 *  - 两处 .event-time（当日日程 / 日程管理）插值必须走 formatBusinessDateTime；
 *  - legacy /calendar/event/list 返回 snake_case，loadCalEvents 必须归一起止时间键名；
 *  - 真机三种历史格式（ISO-T / 带秒 / 空格分钟）统一为 YYYY-MM-DD HH:mm，脏值回落原串。
 * 正向 7 条 + 变异反证 4 条（每条反证都断言真实的失败输出）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatBusinessDateTime } from '../utils/date'

const SRC = readFileSync(resolve(import.meta.dirname, 'CalendarApp.vue'), 'utf8')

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

/** 取两处事件渲染的 .event-time 插值表达式（排除留言 createTime 的 m 行）。 */
function timeExpressions(src: string): string[] {
  const lines = src.split('\n').filter((line) => line.includes('class="event-time"') && line.includes('evt.'))
  return lines
    .flatMap((line) => Array.from(line.matchAll(/\{\{(.*?)\}\}/g), (m) => m[1].trim()))
    .filter((expr) => expr.includes('startTime') || expr.includes('endTime'))
}

function evalExpression(expr: string, evt: Record<string, unknown>): unknown {
  return new Function('evt', 'formatBusinessDateTime', 'return (' + expr + ')')(evt, formatBusinessDateTime)
}

/** 正向守卫：4 个插值都必须调用 formatBusinessDateTime（不得直出字段）。 */
function guardFormatted(src: string): void {
  const exprs = timeExpressions(src)
  if (exprs.length !== 4) throw new Error('两处 .event-time 应各有起止两个插值，实际 ' + exprs.length)
  for (const expr of exprs) {
    if (!expr.includes('formatBusinessDateTime(')) throw new Error('event-time 未调用 formatBusinessDateTime：' + expr)
  }
}

/** 正向守卫：三种真实输入经插值求值后必须是 YYYY-MM-DD HH:mm。 */
function guardOutputs(src: string): void {
  for (const expr of timeExpressions(src)) {
    for (const input of REAL_INPUTS) {
      const out = String(evalExpression(expr, { startTime: input, endTime: input }))
      if (!/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/.test(out)) throw new Error('event-time 输出不是 YYYY-MM-DD HH:mm：' + out)
    }
  }
}

/** 从源码取出 normalizeCalendarEvent，剥掉 TS 标注后求值。 */
function normalizeFn(src: string): (row: any) => any {
  const start = src.indexOf('function normalizeCalendarEvent(')
  if (start < 0) throw new Error('缺少 normalizeCalendarEvent')
  const end = src.indexOf('\n}', start)
  if (end < 0) throw new Error('normalizeCalendarEvent 未闭合')
  const body = src.slice(start, end + 2).replace(/\(row: any\): CalendarEvent/, '(row)')
  return new Function('return (' + body + ')')()
}

/** 正向守卫：snake_case 行必须取到起止时间。 */
function guardLegacyRow(src: string): void {
  const row = normalizeFn(src)(LEGACY_ROW)
  if (!row.startTime || !row.endTime) throw new Error('snake_case 行未取到起止时间：' + JSON.stringify({ startTime: row.startTime, endTime: row.endTime }))
}

/** 捕获守卫的真实失败输出；通过时返回空串。 */
function failureOf(fn: () => void): string {
  try { fn(); return '' } catch (error) { return error instanceof Error ? error.message : String(error) }
}

const direct = SRC.replaceAll(
  '{{ formatBusinessDateTime(evt.startTime) }} - {{ formatBusinessDateTime(evt.endTime) }}',
  '{{ evt.startTime }} - {{ evt.endTime }}',
)
const sliced = SRC.replaceAll('formatBusinessDateTime(evt.startTime)', 'String(evt.startTime).slice(0, 16)')
const noSnake = SRC.replace(
  "startTime: String(row.startTime ?? row.start_time ?? '')",
  "startTime: String(row.startTime ?? '')",
)

describe('R541 日历事件时间可读：正向', () => {
  it('①两处 .event-time 插值都调用 formatBusinessDateTime，不再直出字段', () => {
    expect(() => guardFormatted(SRC)).not.toThrow()
    expect(timeExpressions(SRC)).toHaveLength(4)
    expect(SRC).not.toContain('{{ evt.startTime }}')
    expect(SRC).not.toContain('{{ evt.endTime }}')
  })

  it('②三种真实输入经插值求值都得到 YYYY-MM-DD HH:mm（无 T、无秒、无微秒）', () => {
    expect(() => guardOutputs(SRC)).not.toThrow()
    for (const expr of timeExpressions(SRC)) {
      for (const input of REAL_INPUTS) {
        const out = String(evalExpression(expr, { startTime: input, endTime: input }))
        expect(out, input).toBe(EXPECTED[input])
        expect(out, input).not.toContain('T')
        expect(out, input).not.toMatch(/:\d{2}:\d{2}/)
        expect(out, input).not.toMatch(/\.\d+/)
      }
    }
  })

  it('③脏值回落原串且不抛错，绝不出现 Invalid Date', () => {
    for (const expr of timeExpressions(SRC)) {
      for (const dirty of ['s', 'not-a-date', '2026-02-30 10:00']) {
        let out = ''
        expect(() => { out = String(evalExpression(expr, { startTime: dirty, endTime: dirty })) }).not.toThrow()
        expect(out).toBe(dirty)
        expect(out).not.toContain('Invalid Date')
      }
    }
  })

  it('④起止仍用「 - 」连接，.event-time 结构与地点片段零改动', () => {
    expect(SRC).toContain('<div class="event-time">{{ formatBusinessDateTime(evt.startTime) }} - {{ formatBusinessDateTime(evt.endTime) }}</div>')
    expect(SRC).toContain('<div class="event-time">{{ formatBusinessDateTime(evt.startTime) }} - {{ formatBusinessDateTime(evt.endTime) }}<span v-if="evt.location"> · 📍{{ evt.location }}</span></div>')
  })

  it('⑤真实 legacy snake_case 行经归一早取到起止时间，其余键原样保留', () => {
    const row = normalizeFn(SRC)(LEGACY_ROW)
    expect(row.startTime).toBe('2026-12-15T09:00')
    expect(row.endTime).toBe('2026-12-15T10:00')
    expect(row.id).toBe(LEGACY_ROW.id)
    expect(row.title).toBe(LEGACY_ROW.title)
    expect(row.location).toBeNull()
    expect(row.calendar_id).toBe(LEGACY_ROW.calendar_id)
    expect(row.all_day).toBe(false)
    expect(row.visibility).toBe('PUBLIC')
  })

  it('⑥camelCase 行仍可用（归一不吞已有键）', () => {
    const row = normalizeFn(SRC)({ id: 'x', title: 't', startTime: '2026-11-21 12:22', endTime: '2026-11-21 13:22' })
    expect(row.startTime).toBe('2026-11-21 12:22')
    expect(row.endTime).toBe('2026-11-21 13:22')
  })

  it('⑦loadCalEvents 对 legacy 行真正调用归一', () => {
    expect(SRC).toContain('Array.isArray(r?.data) ? r.data : []')
    expect(SRC).toContain('rows.map((row) => normalizeCalendarEvent(row ?? {}))')
    expect(() => guardLegacyRow(SRC)).not.toThrow()
  })
})

describe('R541 变异反证', () => {
  it('⑧去掉键名归一 → 判红', () => {
    expect(noSnake).not.toBe(SRC)
    expect(failureOf(() => guardLegacyRow(noSnake))).toBe('snake_case 行未取到起止时间：{"startTime":"","endTime":"2026-12-15T10:00"}')
  })

  it('⑨插值改回直出 evt.startTime → 判红', () => {
    expect(direct).not.toBe(SRC)
    expect(failureOf(() => guardFormatted(direct))).toBe('event-time 未调用 formatBusinessDateTime：evt.startTime')
  })

  it('⑩只截断到 16 字符（伪「去秒」）→ 判红并暴露 ISO-T 输出', () => {
    expect(sliced).not.toBe(SRC)
    expect(failureOf(() => guardOutputs(sliced))).toBe('event-time 输出不是 YYYY-MM-DD HH:mm：2026-11-21T15:01')
  })

  it('⑪调用换成 String() 恒等（去掉格式化）→ 判红', () => {
    const identity = SRC.replaceAll('formatBusinessDateTime(evt.startTime)', 'String(evt.startTime)')
    expect(identity).not.toBe(SRC)
    expect(failureOf(() => guardFormatted(identity))).toBe('event-time 未调用 formatBusinessDateTime：String(evt.startTime)')
  })
})
