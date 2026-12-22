// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it } from 'vitest'
import { formatMoney, formatNumber, formatPercent } from './formatNumber'

describe('formatPercent：百分比统一格式（R164）', () => {
  it('把 0..1 比例转成带 % 的字符串，小数位固定', () => {
    expect(formatPercent(0)).toBe('0.0%')
    expect(formatPercent(0.5)).toBe('50.0%')
    expect(formatPercent(0.1234, 2)).toBe('12.34%')
    expect(formatPercent(1, 0)).toBe('100%')
    expect(formatPercent(0.6666, 0)).toBe('67%')
  })

  it('接受数值字符串，与后端数字字段保持一致', () => {
    expect(formatPercent('0.25', 0)).toBe('25%')
    expect(formatPercent('1', 0)).toBe('100%')
  })

  it('无数据/无效比例统一占位符，不再出现 NaN%/undefined%/误导性 100%', () => {
    for (const bad of [
      null,
      undefined,
      '',
      'abc',
      Number.NaN,
      Number.POSITIVE_INFINITY,
      Number.NEGATIVE_INFINITY,
      -0.1,
      -1,
    ]) {
      expect(formatPercent(bad)).toBe('—')
    }
    // 方向分布等场景总数 0 时 count/total 产生 NaN，必须占位而非 'NaN%'
    expect(formatPercent(0 / 0)).toBe('—')
  })
})

describe('formatNumber：千分位数字（不依赖浏览器 locale）', () => {
  it('整数分组，数值字符串同样接受', () => {
    expect(formatNumber(0)).toBe('0')
    expect(formatNumber(999)).toBe('999')
    expect(formatNumber(1000)).toBe('1,000')
    expect(formatNumber(1234567)).toBe('1,234,567')
    expect(formatNumber('1234.5', 1)).toBe('1,234.5')
  })

  it('小数位四舍五入', () => {
    expect(formatNumber(1234.567, 2)).toBe('1,234.57')
    expect(formatNumber(2.5, 0)).toBe('3')
  })

  it('负数保留符号，负零不输出 -0', () => {
    expect(formatNumber(-1234.5, 1)).toBe('-1,234.5')
    expect(formatNumber(-0.4, 0)).toBe('0')
  })

  it('无效值统一占位', () => {
    for (const bad of [null, undefined, '', 'abc', Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
      expect(formatNumber(bad)).toBe('—')
    }
  })
})

describe('formatMoney：金额展示（只格式化，不做运算）', () => {
  it('两位小数 + 千分位 + ¥', () => {
    expect(formatMoney(1234.5)).toBe('¥1,234.50')
    expect(formatMoney('0.1')).toBe('¥0.10')
    expect(formatMoney(0)).toBe('¥0.00')
  })

  it('负数（退款/差额）符号在 ¥ 前', () => {
    expect(formatMoney(-1234.5)).toBe('-¥1,234.50')
    expect(formatMoney(-0.001)).toBe('¥0.00')
  })

  it('无效值统一占位', () => {
    for (const bad of [null, undefined, '', 'abc', Number.NaN, Number.POSITIVE_INFINITY]) {
      expect(formatMoney(bad)).toBe('—')
    }
  })
})
