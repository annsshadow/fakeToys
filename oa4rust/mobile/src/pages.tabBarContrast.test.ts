// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t68 契约：H5 底部 tabBar 文字对背景的 WCAG AA 对比度。
 * 真解析 pages.json 的十六进制颜色并按 WCAG 2.x 相对亮度公式计算，不写死期望色值；
 * 反证把未激活色改回历史值 #90979f，判定必须报出未达标项。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

interface TabBar {
  color: string
  selectedColor: string
  backgroundColor: string
}

const pagesJson = JSON.parse(readFileSync(resolve(import.meta.dirname, 'pages.json'), 'utf8')) as { tabBar: TabBar }

const MIN_RATIO = 4.5

function channel(v: number): number {
  const c = v / 255
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

function relativeLuminance(hex: string): number {
  const m = /^#([0-9a-f]{6})$/i.exec(hex.trim())
  if (!m) throw new Error('not a 6-digit hex color: ' + hex)
  const n = parseInt(m[1], 16)
  const r = channel((n >> 16) & 0xff)
  const g = channel((n >> 8) & 0xff)
  const b = channel(n & 0xff)
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrastRatio(a: string, b: string): number {
  const la = relativeLuminance(a)
  const lb = relativeLuminance(b)
  const hi = Math.max(la, lb)
  const lo = Math.min(la, lb)
  return (hi + 0.05) / (lo + 0.05)
}

function lowContrastEntries(tabBar: TabBar): string[] {
  const pairs: Array<[string, string]> = [
    ['未激活文字 color', tabBar.color],
    ['选中文字 selectedColor', tabBar.selectedColor],
  ]
  return pairs
    .filter(([, fg]) => contrastRatio(fg, tabBar.backgroundColor) < MIN_RATIO)
    .map(([label, fg]) => label + ' ' + fg + ' on ' + tabBar.backgroundColor + ' = ' + contrastRatio(fg, tabBar.backgroundColor).toFixed(2) + ':1')
}

describe('t68 H5 tabBar 文字对比度', () => {
  it('未激活与选中文字对背景均达 WCAG AA 4.5:1', () => {
    expect(lowContrastEntries(pagesJson.tabBar)).toEqual([])
  })

  it('实测数字：历史 #90979f 不达标，当前配置达标', () => {
    const bg = pagesJson.tabBar.backgroundColor
    expect(contrastRatio('#90979f', bg)).toBeLessThan(MIN_RATIO)
    expect(contrastRatio(pagesJson.tabBar.color, bg)).toBeGreaterThanOrEqual(MIN_RATIO)
  })

  it('反证：把未激活色改回 #90979f 后判定必须报出未达标项', () => {
    const mutated: TabBar = { ...pagesJson.tabBar, color: '#90979f' }
    const bad = lowContrastEntries(mutated)
    expect(bad).toHaveLength(1)
    expect(bad[0]).toContain('#90979f')
    expect(contrastRatio('#90979f', mutated.backgroundColor)).toBeLessThan(MIN_RATIO)
  })
})
