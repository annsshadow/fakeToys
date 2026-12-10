// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t69 契约：今日焦点主卡「立即处理」不得与父卡同色。
 * 解析局部样式规则与 App.vue 设计令牌，按 WCAG 公式实算亮/暗两套主题的对比度；
 * 反证删掉局部 color 规则后判定必须失败。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const indexSrc = readFileSync(resolve(here, 'index/index.vue'), 'utf8')
const componentsCss = readFileSync(resolve(here, '../theme/mobile-components.css'), 'utf8')
const appSrc = readFileSync(resolve(here, '../App.vue'), 'utf8')

const MIN_RATIO = 4.5
const RULE = /\.focus-primary\s+\.focus-cta\s*\{([^}]*)\}/

function ruleBody(source: string): string | null {
  const m = RULE.exec(source)
  return m ? m[1] : null
}

function declaredColor(source: string): string | null {
  const body = ruleBody(source)
  if (body === null) return null
  const m = /(?:^|;)\s*color\s*:\s*([^;]+);/.exec(body)
  return m ? m[1].trim() : null
}

function violations(source: string): string[] {
  const color = declaredColor(source)
  const out: string[] = []
  if (color === null) out.push('missing explicit color')
  else if (/\bvar\(--brand\)/.test(color)) out.push('still var(--brand)')
  return out
}

function token(source: string, name: string): string {
  const m = new RegExp('--' + name + ':\\s*(#[0-9a-fA-F]{6})').exec(source)
  if (!m) throw new Error('token not found: ' + name)
  return m[1]
}

function channel(v: number): number {
  const c = v / 255
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

function luminance(hex: string): number {
  const n = parseInt(hex.slice(1), 16)
  return 0.2126 * channel((n >> 16) & 0xff) + 0.7152 * channel((n >> 8) & 0xff) + 0.0722 * channel(n & 0xff)
}

function contrast(a: string, b: string): number {
  const la = luminance(a)
  const lb = luminance(b)
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

describe('t69 今日焦点主卡 CTA 对比度', () => {
  it('局部规则显式覆盖为 var(--surface)，不再继承品牌色', () => {
    expect(declaredColor(indexSrc)).toBe('var(--surface)')
    expect(violations(indexSrc)).toEqual([])
  })

  it('全局 .o2-cta-link 仍保持品牌色（白底场景零回归）', () => {
    const global = /\.o2-cta-link\s*\{([^}]*)\}/.exec(componentsCss)
    expect(global).not.toBeNull()
    expect(global?.[1]).toMatch(/color:\s*var\(--brand\)/)
  })

  it('亮色主题：白字对品牌底 ≥4.5:1', () => {
    const surface = token(appSrc, 'color-surface')
    const brand = token(appSrc, 'color-primary')
    expect(contrast(surface, brand)).toBeGreaterThanOrEqual(MIN_RATIO)
  })

  it('暗色主题：深色字对浅品牌底 ≥4.5:1', () => {
    const surface = token(appSrc, 'dark-surface')
    const brand = token(appSrc, 'dark-brand')
    expect(contrast(surface, brand)).toBeGreaterThanOrEqual(MIN_RATIO)
  })

  it('反证：删掉局部 color 规则后判定必须失败', () => {
    const mutated = indexSrc.replace(RULE, '')
    expect(violations(mutated)).toContain('missing explicit color')
    expect(violations(indexSrc)).toEqual([])
  })
})
