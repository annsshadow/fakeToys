// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * H5 暗色对比度契约：品牌渐变 CTA、考勤状态字、占位符。
 * 期望值来自 headless Chromium（390 宽）实测；本测试用同一 WCAG 2.1 公式复算，
 * 并断言亮色权威值（App.vue:109/:110）与 ai-brand-fill 暗色规则零改动。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const ROOT = import.meta.dirname
const APP = readFileSync(resolve(ROOT, 'App.vue'), 'utf8')
const ATTENDANCE = readFileSync(resolve(ROOT, 'pages/attendance/attendance.vue'), 'utf8')

interface Rgb { r: number; g: number; b: number }

function hex(value: string): Rgb {
  const m = value.trim().match(/^#([0-9a-f]{6})$/i)
  if (!m) throw new Error('not a hex color: ' + value)
  const n = parseInt(m[1], 16)
  return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255 }
}

function luminance(c: Rgb): number {
  const channel = (v: number): number => {
    const s = v / 255
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
  }
  return 0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
}

function contrast(a: Rgb, b: Rgb): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}

function body(source: string, pattern: RegExp): string {
  const match = source.match(pattern)
  expect(match, 'missing rule: ' + pattern).not.toBeNull()
  return match?.[1] ?? ''
}

function firstHex(text: string): string {
  return text.match(/#[0-9a-f]{6}/i)?.[0] ?? ''
}

describe('H5 暗色对比度：CTA / 考勤状态字 / 占位符', () => {
  it('亮色权威令牌与 ai-brand-fill 暗色规则零改动', () => {
    expect(APP).toContain('--color-success-text: #1e7e34;')
    expect(APP).toContain('--color-placeholder: #c0c4cc;')
    expect(APP).toContain('--color-primary: #4f46e5;')
    expect(APP).toContain("[data-theme='dark'] .ai-brand-fill {\n  background: var(--dark-brand) !important;\n}")
  })

  it('暗色块只新增占位符覆写，--color-primary 语义仍是 --dark-brand', () => {
    const dark = body(APP, /\[data-theme='dark'\]\s*\{([\s\S]*?)\n\}/)
    expect(dark).toContain('--color-placeholder: var(--dark-ink-muted);')
    expect(dark).toContain('--color-primary: var(--dark-brand);')
    expect(dark).not.toMatch(/--color-primary:\s*#/)
  })

  it('暗色实心 CTA：白字对深一档渐变两端均 >= 4.5:1（实测 6.29 / 9.93）', () => {
    const rule = body(
      APP,
      /\[data-theme='dark'\]\s+uni-page-body\s+\.o2-cta-btn\.o2-cta-btn:not\(\.is-ghost\):not\(\.is-danger\):not\(\.is-muted\)\s*\{([^}]*)\}/,
    )
    const bgLine = rule.split('\n').find((line) => line.includes('background')) ?? ''
    const stops = bgLine.match(/#[0-9a-f]{6}/gi) ?? []
    expect(stops.length, '渐变需至少两个色停').toBeGreaterThanOrEqual(2)
    const fg = hex(firstHex(rule.split('\n').find((line) => line.trim().startsWith('color:')) ?? ''))
    for (const stop of stops) expect(contrast(fg, hex(stop)), stop).toBeGreaterThanOrEqual(4.5)
    // 反证：旧口径 #111623 文字落在旧渐变深端 #4f46e5 仅 2.87:1；白字落在旧亮端 #818cf8 也不足。
    expect(contrast(hex('#111623'), hex('#4f46e5'))).toBeLessThan(4.5)
    expect(contrast(hex('#ffffff'), hex('#818cf8'))).toBeLessThan(4.5)
  })

  it('暗色占位符：div.uni-input-placeholder 消费提亮令牌且 >= 4.5:1', () => {
    expect(APP).toMatch(/\[data-theme='dark'\]\s+\.uni-input-placeholder\s*\{\s*color:\s*var\(--color-placeholder\);\s*\}/)
    const muted = hex('#94a3b8')
    expect(contrast(muted, hex('#111623'))).toBeGreaterThanOrEqual(4.5)
    expect(contrast(muted, hex('#080b12'))).toBeGreaterThanOrEqual(4.5)
    // 反证：未提亮的默认 #808080 在暗色卡上明显更弱。
    expect(contrast(hex('#808080'), hex('#111623'))).toBeLessThan(contrast(muted, hex('#111623')))
  })

  it('考勤「正常」暗色 >= 4.5:1，亮色规则保持 --color-success-text', () => {
    expect(ATTENDANCE).toContain('.rec-result {\n  font-size: 24rpx;\n  color: var(--color-success-text);\n}')
    const rule = body(ATTENDANCE, /\[data-theme='dark'\]\s+\.rec-result\s*\{([^}]*)\}/)
    expect(rule).toContain('color: var(--dark-success);')
    // attendance.vue 内不得出现字面色值（与 R13 同一守卫）。
    expect(ATTENDANCE).not.toMatch(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/)
    const token = APP.match(/--dark-success:\s*(#[0-9a-f]{6});/i)?.[1] ?? ''
    const fg = hex(token)
    expect(contrast(fg, hex('#111623'))).toBeGreaterThanOrEqual(4.5)
    // 反证：亮底用的 #1e7e34 在暗色卡上仅 3.52:1。
    expect(contrast(hex('#1e7e34'), hex('#111623'))).toBeLessThan(4.5)
  })
})
