// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R501 回收站主按钮前景对比度契约（WCAG 2.1 AA 1.4.3，文字 ≥4.5:1）。
 *
 * 亮色下 RecycleApp 的「刷新列表」按钮（.btn-primary）前景写死 #000，叠在品牌实心
 * 底 #4f46e5 上实测 3.34:1，低于 AA。RecycleApp.vue 的 <style scoped> 被 R97 做
 * SHA 校验、.btn-primary 原行被 R474 逐字锁定，一个字节都不能动，因此修复只能落在
 * o2-design.css 末尾的主题前缀覆盖层（前景 --on-brand）。本测试解析真实令牌源与
 * 覆盖规则并计算 WCAG 对比度，同时反向证明旧前景必红：删掉覆盖或改回 #000 都会失败。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
// views → src → desktop → apps → frontend
const frontendRoot = path.resolve(here, '../../../..')
const designCss = readFileSync(path.join(here, '../styles/o2-design.css'), 'utf8')
const themeCss = readFileSync(path.join(frontendRoot, 'packages/ui/src/theme/dark.css'), 'utf8')
const recycle = readFileSync(path.join(here, 'RecycleApp.vue'), 'utf8')

const AA_NORMAL_TEXT = 4.5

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
  const full = raw.length === 3 ? raw.split('').map((c) => c + c).join('') : raw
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

/** RecycleApp 里被锁定的 .btn-primary 原前景（#000）。 */
const originalForeground = recycle.match(/\.btn-primary\{[^}]*color:\s*(#[0-9a-fA-F]{3,8})/)?.[1] ?? ''

/** 主题覆盖层里回收站主按钮的生效前景；规则不存在时返回 null。 */
function overrideForeground(css: string, theme: 'dark' | 'light'): string | null {
  const body = css.match(
    new RegExp(`\\[data-theme="${theme}"\\][^{}]*recycle-business-view[^{}]*\\.btn-primary\\s*\\{([^}]*)\\}`),
  )?.[1]
  if (!body) return null
  const value = body.match(/color:\s*([^;]+)/)?.[1]?.trim()
  if (!value) return null
  const token = value.match(/^var\((--[a-z-]+)\)$/)?.[1]
  return token ? cssVar(themeBlock(theme), token) : value
}

// .btn-primary 的底是 var(--brand)；o2-design.css:30/72 让 --brand 两主题都与
// dark.css 的 --color-primary 同值，所以这里按 R490 的口径读 --color-primary。
describe('R501 回收站主按钮前景对比度（WCAG 2.1 AA / 1.4.3）', () => {
  it('RecycleApp 的 .btn-primary 原行仍在（R474/R97 锁定对象不得被本修复替换）', () => {
    // t803：容忍空白/换行（格式化不应让这条守卫变红），仍是同一段被锁定的声明。
    expect(recycle).toMatch(
      /\.btn-primary\s*\{\s*padding:\s*8px 20px;\s*background:\s*var\(--brand\)/,
    )
    expect(originalForeground, '.btn-primary 原前景须可定位').toMatch(/^#[0-9a-fA-F]{3,8}$/)
  })

  it('覆盖层只新增一条回收站规则、带主题前缀，不改全局 .btn-primary', () => {
    const selectors = [...designCss.matchAll(/([^{}]*\.btn-primary[^{}]*)\{/g)].map((m) => m[1].trim())
    expect(selectors, 'o2-design.css 里 .btn-primary 规则数量').toHaveLength(1)
    expect(selectors[0]).toContain('[data-theme="light"]')
    expect(selectors[0]).toContain('[data-testid="recycle-business-view"]')
    expect(designCss).toMatch(
      /\[data-theme="light"\]\s*\[data-testid="recycle-business-view"\]\s*\.btn-primary\s*\{[^}]*color:\s*var\(--on-brand\)/,
    )
  })

  it('亮色：覆盖后前景在品牌实心底上 ≥ 4.5:1，且旧前景必红（反证）', () => {
    const brand = cssVar(themeBlock('light'), '--color-primary')
    const fixed = overrideForeground(designCss, 'light')
    expect(fixed, '亮色覆盖规则缺失').not.toBeNull()
    const ratio = contrastRatio(fixed as string, brand)
    expect(ratio, `亮色修复后 ${fixed} on ${brand} = ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(AA_NORMAL_TEXT)
    // 反证 1：没有覆盖时回到 RecycleApp 原前景，必须低于 AA（本测试能红）。
    const before = contrastRatio(originalForeground, brand)
    expect(before, `亮色修复前 ${originalForeground} on ${brand} = ${before.toFixed(2)}:1 应低于 AA`).toBeLessThan(AA_NORMAL_TEXT)
    // 反证 2：把覆盖值改成 #000 也必须低于 AA。
    expect(contrastRatio('#000000', brand)).toBeLessThan(AA_NORMAL_TEXT)
  })

  it('暗色：不覆盖（原前景已达标），且 ≥ 4.5:1', () => {
    const brand = cssVar(themeBlock('dark'), '--color-primary')
    expect(overrideForeground(designCss, 'dark'), '暗色不应新增覆盖，以免降低已达标的对比度').toBeNull()
    const ratio = contrastRatio(originalForeground, brand)
    expect(ratio, `暗色 ${originalForeground} on ${brand} = ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(AA_NORMAL_TEXT)
  })
})
