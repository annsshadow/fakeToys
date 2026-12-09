// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 品牌实心底上的前景色契约（WCAG 2.1 AA 1.4.3，文字 ≥4.5:1）。
 *
 * 品牌实心控件（主按钮、选中标签、头像）的前景长期写死为 #fff。亮色主题的品牌色
 * #4f46e5 上白字 6.29:1 达标，但暗色主题的品牌色提亮为 #818cf8，白字实测只有
 * 2.98:1，远低于 AA。修法不是逐处改 #fff，而是新增语义令牌 --on-brand（暗 #0b1020 /
 * 亮 #ffffff），让前景随主题切换；本测试直接解析 dark.css 的两个主题块并计算 WCAG
 * 相对亮度对比度，把这条标准钉死：任何把 --on-brand 调回低对比的改动都会立刻变红。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const frontendRoot = path.resolve(here, '../../../..')
const themeCss = readFileSync(path.join(frontendRoot, 'packages/ui/src/theme/dark.css'), 'utf8')

/** 取 [data-theme="x"] 的花括号块内容。 */
function themeBlock(theme: 'dark' | 'light'): string {
  const start = themeCss.indexOf(`[data-theme="${theme}"]`)
  expect(start, `主题块 ${theme} 不存在`).toBeGreaterThan(-1)
  const open = themeCss.indexOf('{', start)
  const close = themeCss.indexOf('}', open)
  return themeCss.slice(open + 1, close)
}

/** 从主题块中取一个十六进制 CSS 变量值。 */
function cssVar(block: string, name: string): string {
  const match = block.match(new RegExp(`${name}:\\s*(#[0-9a-fA-F]{3,8})`))
  if (!match) throw new Error(`主题块缺少 CSS 变量 ${name}`)
  return match[1]
}

function srgbToLinear(channel: number): number {
  const c = channel / 255
  return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

/** WCAG 2.1 相对亮度（sRGB，D65）。 */
function luminance(hex: string): number {
  const raw = hex.replace('#', '')
  const full =
    raw.length === 3
      ? raw
          .split('')
          .map((c) => c + c)
          .join('')
      : raw
  const r = srgbToLinear(parseInt(full.slice(0, 2), 16))
  const g = srgbToLinear(parseInt(full.slice(2, 4), 16))
  const b = srgbToLinear(parseInt(full.slice(4, 6), 16))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

function contrastRatio(a: string, b: string): number {
  const la = luminance(a)
  const lb = luminance(b)
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

const AA_NORMAL_TEXT = 4.5

describe('品牌实心底上的前景色标准（WCAG 2.1 AA / 1.4.3）', () => {
  for (const theme of ['dark', 'light'] as const) {
    it(`${theme} 主题下 --on-brand 在 --color-primary 上 ≥ ${AA_NORMAL_TEXT}:1`, () => {
      const block = themeBlock(theme)
      const onBrand = cssVar(block, '--on-brand')
      const brand = cssVar(block, '--color-primary')
      const ratio = contrastRatio(onBrand, brand)
      expect(
        ratio,
        `${theme}: --on-brand ${onBrand} on --color-primary ${brand} = ${ratio.toFixed(2)}:1 (< ${AA_NORMAL_TEXT})`,
      ).toBeGreaterThanOrEqual(AA_NORMAL_TEXT)
    })
  }

  it('两个主题块都定义了 --on-brand，且不是同一个值（前景需随主题切换）', () => {
    const dark = cssVar(themeBlock('dark'), '--on-brand')
    const light = cssVar(themeBlock('light'), '--on-brand')
    expect(dark.toLowerCase()).not.toBe(light.toLowerCase())
  })
})
