// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import { formatBusinessDateTime } from './date'

/** 独立对照口径：直接用 Date 的本地字段拼 YYYY-MM-DD HH:mm，不复用被测实现。 */
function localStamp(d: Date): string {
  const p = (n: number): string => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

describe('formatBusinessDateTime（YYYY-MM-DD HH:mm，截到分）', () => {
  it('微秒 + 时区后缀截到分，不回声小数与偏移', () => {
    const input = '2026-12-10 07:24:30.622218+08'
    const out = formatBusinessDateTime(input)
    expect(out).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/)
    expect(out).toBe(localStamp(new Date(input)))
  })

  it('无时区串保留到分，秒被截掉', () => {
    expect(formatBusinessDateTime('2026-12-03 09:00')).toBe('2026-12-03 09:00')
    expect(formatBusinessDateTime('2026-12-03 09:00:59')).toBe('2026-12-03 09:00')
  })

  it('纯日期串补零点', () => {
    expect(formatBusinessDateTime('2026-12-01')).toBe('2026-12-01 00:00')
  })

  it('Date 实例按本地字段输出', () => {
    expect(formatBusinessDateTime(new Date(2026, 11, 10, 7, 24, 30))).toBe('2026-12-10 07:24')
  })

  it('解析失败回落原始值（既有语义不变）', () => {
    expect(formatBusinessDateTime('not-a-date')).toBe('not-a-date')
    expect(formatBusinessDateTime('')).toBe('')
  })
})

describe('formatBusinessDateTime 反证（旧形态必须失守）', () => {
  const MICRO = '2026-12-10 07:24:30.622218+08'

  it('不含斜杠日期', () => {
    expect(formatBusinessDateTime(MICRO)).not.toContain('/')
    expect(formatBusinessDateTime('2026/01/02 08:00')).not.toContain('/')
  })

  it('不含微秒点号小数', () => {
    expect(formatBusinessDateTime(MICRO)).not.toContain('.')
  })

  it('不含 +08 偏移后缀', () => {
    expect(formatBusinessDateTime(MICRO)).not.toContain('+08')
  })
})
