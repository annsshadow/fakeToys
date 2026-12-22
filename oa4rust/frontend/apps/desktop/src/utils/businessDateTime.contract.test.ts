// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import { formatBusinessDateTime } from './date'

describe('formatBusinessDateTime（YYYY-MM-DD HH:mm，截到分）', () => {
  it('微秒 + 时区后缀截到分，不回声小数与偏移', () => {
    const input = '2026-12-10 07:24:30.622218+08'
    const out = formatBusinessDateTime(input)
    expect(out).toMatch(/^\d{4}-\d{2}-\d{2} \d{2}:\d{2}$/)
    // 显式北京墙钟期望值：不依赖测试机的本地时区。
    expect(out).toBe('2026-12-10 07:24')
  })

  it('无时区串保留到分，秒被截掉', () => {
    expect(formatBusinessDateTime('2026-12-03 09:00')).toBe('2026-12-03 09:00')
    expect(formatBusinessDateTime('2026-12-03 09:00:59')).toBe('2026-12-03 09:00')
  })

  it('纯日期串补零点', () => {
    expect(formatBusinessDateTime('2026-12-01')).toBe('2026-12-01 00:00')
  })

  it('Date 实例按业务时区（UTC+8）输出', () => {
    // 显式 UTC 瞬时：2026-12-09 23:24:30Z 即北京 2026-12-10 07:24。
    expect(formatBusinessDateTime(new Date('2026-12-09T23:24:30Z'))).toBe('2026-12-10 07:24')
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
