// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t74 契约：暗色主题令牌链必须在 page 同层闭合，且主题挂全局容器。
 * 真解析 App.vue 的令牌声明并沿 var() 链解析，按 WCAG 公式实算
 * .o2-title / .o2-subtitle 对暗色底的对比度；反证删掉别名覆写必须失败。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const appSrc = readFileSync(resolve(here, 'App.vue'), 'utf8')
const mineSrc = readFileSync(resolve(here, 'pages/mine/mine.vue'), 'utf8')
const componentsCss = readFileSync(resolve(here, 'theme/mobile-components.css'), 'utf8')

const MIN_RATIO = 4.5
const DARK_BLOCK = /\[data-theme='dark'\]\s*\{([^}]*)\}/

function darkBlock(source: string): string {
  const m = DARK_BLOCK.exec(source)
  if (!m) throw new Error('dark theme block not found')
  return m[1]
}

function collect(source: string): Map<string, string> {
  const map = new Map<string, string>()
  for (const m of source.matchAll(/--([a-z0-9-]+)\s*:\s*([^;]+);/g)) map.set('--' + m[1], m[2].trim())
  return map
}

function firstCollect(source: string): Map<string, string> {
  const map = new Map<string, string>()
  for (const m of source.matchAll(/--([a-z0-9-]+)\s*:\s*([^;]+);/g)) if (!map.has('--' + m[1])) map.set('--' + m[1], m[2].trim())
  return map
}

function aliasIn(block: string, name: string): string | null {
  const m = new RegExp('(?:^|;)\\s*' + name + '\\s*:\\s*([^;]+);').exec(';' + block)
  return m ? m[1].trim() : null
}

function resolveValue(value: string, tokens: Map<string, string>, depth = 0): string {
  if (depth > 8) throw new Error('var() chain too deep: ' + value)
  const m = /^var\(\s*(--[a-z0-9-]+)\s*(?:,\s*([^)]+))?\)$/.exec(value.trim())
  if (!m) return value.trim()
  const next = tokens.get(m[1]) ?? m[2]
  if (!next) throw new Error('unresolved token: ' + m[1])
  return resolveValue(next, tokens, depth + 1)
}

function darkToken(source: string, name: string): string {
  const declared = aliasIn(darkBlock(source), name)
  if (!declared) throw new Error('dark alias missing: ' + name)
  return resolveValue(declared, collect(source))
}

function channel(v: number): number {
  const c = v / 255
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

function luminance(hex: string): number {
  const m = /^#([0-9a-f]{6})$/i.exec(hex.trim())
  if (!m) throw new Error('not a 6-digit hex color: ' + hex)
  const n = parseInt(m[1], 16)
  return 0.2126 * channel((n >> 16) & 0xff) + 0.7152 * channel((n >> 8) & 0xff) + 0.0722 * channel(n & 0xff)
}

function contrast(a: string, b: string): number {
  const la = luminance(a)
  const lb = luminance(b)
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05)
}

describe('t74 暗色主题令牌链', () => {
  it('暗色块补齐旧别名覆写，全部由 --dark-* 驱动', () => {
    const pairs: Array<[string, string]> = [
      ['--ink', '--dark-ink'],
      ['--ink-secondary', '--dark-ink-secondary'],
      ['--ink-muted', '--dark-ink-muted'],
      ['--surface', '--dark-surface'],
      ['--brand', '--dark-brand'],
      ['--canvas', '--dark-canvas'],
      ['--hairline', '--dark-hairline'],
      ['--overlay', '--dark-overlay'],
      ['--brand-soft', '--dark-surface-2'],
    ]
    for (const [name, target] of pairs) {
      expect(aliasIn(darkBlock(appSrc), name), name).toBe('var(' + target + ')')
    }
  })

  it('主题挂在全局容器（html + uni-page-body），单页根节点不再复制 data-theme', () => {
    expect(appSrc).toContain('document.documentElement.dataset.theme')
    expect(appSrc).toContain("document.querySelectorAll('uni-page-body')")
    expect(appSrc).toContain('uni.$on(THEME_EVENT, applyTheme)')
    expect(mineSrc).toContain("uni.$emit('oa-theme-change', theme)")
    expect(mineSrc).not.toContain(':data-theme=')
  })

  it('暗色下 .o2-title / .o2-subtitle 对其暗色背景 ≥4.5:1', () => {
    expect(componentsCss).toMatch(/\.o2-title\s*\{[^}]*color:\s*var\(--ink\)/)
    expect(componentsCss).toMatch(/\.o2-subtitle\s*\{[^}]*color:\s*var\(--ink-muted\)/)
    const tokens = collect(appSrc)
    const backgrounds = ['--dark-surface', '--dark-canvas'].map((n) => resolveValue('var(' + n + ')', tokens))
    const title = darkToken(appSrc, '--ink')
    const subtitle = darkToken(appSrc, '--ink-muted')
    for (const bg of backgrounds) {
      expect(contrast(title, bg), 'title ' + title + ' on ' + bg).toBeGreaterThanOrEqual(MIN_RATIO)
      expect(contrast(subtitle, bg), 'subtitle ' + subtitle + ' on ' + bg).toBeGreaterThanOrEqual(MIN_RATIO)
    }
  })

  it('改前基线确实不达标（复现 1.37:1），反证删掉别名覆写必须失败', () => {
    const darkSurface = resolveValue('var(--dark-surface)', collect(appSrc))
    const beforeInk = resolveValue(aliasIn(appSrc, '--ink') ?? '', firstCollect(appSrc))
    const beforeMuted = resolveValue(aliasIn(appSrc, '--ink-muted') ?? '', firstCollect(appSrc))
    expect(contrast(beforeInk, darkSurface)).toBeLessThan(MIN_RATIO)
    expect(contrast(beforeMuted, darkSurface)).toBeLessThan(MIN_RATIO)
    const mutated = appSrc.replace('--ink: var(--dark-ink);', '')
    expect(() => darkToken(mutated, '--ink')).toThrow(/dark alias missing/)
  })
})
