// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import { formatBusinessDate, formatBusinessDateTime } from './date'

/**
 * 业务时区（固定 UTC+8）格式化。
 *
 * 测试不使用本地 getter：无时区串按北京墙钟原样断言，瞬时一律用显式 UTC 构造，
 * 因此在任何浏览器/CI 时区下结果一致。
 */
describe('formatBusinessDateTime：固定 UTC+8 墙钟', () => {
  it('无时区串按北京墙钟原样展示（不做浏览器时区换算）', () => {
    expect(formatBusinessDateTime('2026-12-03 09:00')).toBe('2026-12-03 09:00')
    expect(formatBusinessDateTime('2026-12-03 09:00:59')).toBe('2026-12-03 09:00')
    expect(formatBusinessDateTime('2026/01/02 08:00')).toBe('2026-01-02 08:00')
    expect(formatBusinessDateTime('2026-12-01')).toBe('2026-12-01 00:00')
  })

  it('带 Z 的瞬时换算到 UTC+8，与浏览器时区无关', () => {
    expect(formatBusinessDateTime('2026-11-07T02:30:00Z')).toBe('2026-11-07 10:30')
  })

  it('带 +08 偏移与微秒的串截到分', () => {
    expect(formatBusinessDateTime('2026-12-10 07:24:30.622218+08')).toBe('2026-12-10 07:24')
    expect(formatBusinessDateTime('2026-12-10T09:44:13.727996+08')).toBe('2026-12-10 09:44')
  })

  it('跨日：UTC 前一天 16:30 就是北京次日 00:30', () => {
    expect(formatBusinessDateTime('2025-12-31T16:30:00Z')).toBe('2026-01-01 00:30')
    expect(formatBusinessDateTime('2026-06-15T04:00:00Z')).toBe('2026-06-15 12:00')
  })

  it('Date 实例与时间戳按瞬时换算（用显式 UTC 构造，不依赖本地时区）', () => {
    expect(formatBusinessDateTime(new Date('2026-12-09T23:24:30Z'))).toBe('2026-12-10 07:24')
    expect(formatBusinessDateTime(Date.UTC(2026, 10, 7, 2, 30, 0))).toBe('2026-11-07 10:30')
  })

  it('负时间戳与纪元边界', () => {
    expect(formatBusinessDateTime(0)).toBe('1970-01-01 08:00')
    expect(formatBusinessDateTime(-1)).toBe('1970-01-01 07:59')
    expect(formatBusinessDateTime(-8 * 60 * 60 * 1000)).toBe('1970-01-01 00:00')
  })

  it('无效值回落原始值且永不出现 Invalid Date', () => {
    for (const bad of [
      '',
      'not-a-date',
      '2026-02-30 10:00',
      '2026-11-07 25:00:00',
      Number.NaN,
      Number.POSITIVE_INFINITY,
    ]) {
      expect(formatBusinessDateTime(bad)).not.toContain('Invalid Date')
    }
    expect(formatBusinessDateTime('')).toBe('')
    expect(formatBusinessDateTime('not-a-date')).toBe('not-a-date')
    expect(formatBusinessDateTime(null)).toBe('null')
    expect(formatBusinessDateTime(undefined)).toBe('undefined')
  })
})

describe('formatBusinessDate：同口径只到日', () => {
  it('无时区串取日期部分', () => {
    expect(formatBusinessDate('2026-12-10 23:59:59')).toBe('2026-12-10')
    expect(formatBusinessDate('2026/01/02 08:00')).toBe('2026-01-02')
  })

  it('瞬时按 UTC+8 跨日后取业务日', () => {
    expect(formatBusinessDate('2025-12-31T16:30:00Z')).toBe('2026-01-01')
    expect(formatBusinessDate('2026-12-10T15:59:59Z')).toBe('2026-12-10')
    expect(formatBusinessDate('2026-12-10T16:00:00Z')).toBe('2026-12-11')
  })

  it('无效值返回空串（日期筛选直接排除），可指定展示占位符', () => {
    expect(formatBusinessDate('')).toBe('')
    expect(formatBusinessDate('not-a-date')).toBe('')
    expect(formatBusinessDate(null)).toBe('')
    expect(formatBusinessDate('2026-02-30 10:00')).toBe('')
    expect(formatBusinessDate('not-a-date', '—')).toBe('—')
  })

  it('与 <input type="date"> 的 YYYY-MM-DD 可直接做字符串比较（含跨日边界）', () => {
    const from = '2026-12-21'
    const to = '2026-12-22'
    const inside = formatBusinessDate('2026-12-21T17:00:00Z') // 北京 12-22 01:00
    const before = formatBusinessDate('2026-12-19T17:00:00Z') // 北京 12-20 01:00
    expect(inside >= from && inside <= to).toBe(true)
    expect(before >= from).toBe(false)
  })
})
