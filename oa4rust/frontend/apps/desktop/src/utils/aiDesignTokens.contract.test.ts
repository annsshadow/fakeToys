// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R300 AI 风格令牌层契约：确保 AI-native 设计令牌可落地且不被回归破坏。
 *
 * C9 收敛后，--ai-* 令牌与 .ai-* 类迁入桌面端唯一令牌源 o2-design.css，与基线同源。
 * 本测试钉死三条意图：① 单一令牌源经 main.ts 加载且不依赖旧 theme 导入；
 * ② 双主题各自定义品牌渐变/8px 栅格/克制玻璃面板；③ 组件类只消费令牌、
 * 骨架屏动画走令牌缓动（可被全局 reduced-motion 收敛）。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const desktopRoot = path.resolve(here, '..')
const aiCss = readFileSync(path.join(desktopRoot, 'styles/o2-design.css'), 'utf8')
const mainTs = readFileSync(path.join(desktopRoot, 'main.ts'), 'utf8')
const uiIndex = readFileSync(path.resolve(desktopRoot, '../../../packages/ui/src/index.ts'), 'utf8')

const AI_CLASSES = ['.ai-panel', '.ai-gradient-text', '.ai-brand-fill', '.ai-skeleton-line']

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

/** 按花括号配对取块内容，容忍任意空白与属性引号风格，且支持嵌套规则。 */
export function blockAfter(source: string, opener: RegExp, label: string): string {
  const match = opener.exec(source)
  expect(match, `缺少 ${label}`).not.toBeNull()
  const open = source.indexOf('{', match!.index)
  let depth = 0
  for (let i = open; i < source.length; i += 1) {
    if (source[i] === '{') depth += 1
    else if (source[i] === '}') {
      depth -= 1
      if (depth === 0) return source.slice(open + 1, i)
    }
  }
  throw new Error(`${label} 的花括号不闭合`)
}

function themeBlock(theme: 'dark' | 'light'): string {
  const base = blockAfter(aiCss, /:root\s*\{/, 'light 基线令牌块')
  if (theme === 'dark') {
    const override = blockAfter(aiCss, /:root\.dark,\s*html\.dark,\s*\[data-theme=["']dark["']\]/, 'dark 主题覆盖块')
    return `${base}\n${override}`
  }
  const override = blockAfter(aiCss, /\[data-theme=["']light["']\]/, 'light 主题覆盖块')
  return `${base}\n${override}`
}

export function ruleBlock(cls: string): string {
  return blockAfter(aiCss, new RegExp(`${escapeRegExp(cls)}\\s*\\{`), `${cls} 规则`)
}

function cssVar(block: string, name: string): string {
  const match = block.match(new RegExp(`${escapeRegExp(name)}:\\s*([^;]+)`))
  if (!match) throw new Error(`主题块缺少 CSS 变量 ${name}`)
  return match[1].trim()
}

describe('R300 AI 风格令牌层可落地契约', () => {
  it('AI 令牌与 o2-design.css 同源，经 desktop main.ts 加载且无旧 theme 双轨', () => {
    expect(mainTs).toMatch(/import\s+['"]\.\/styles\/o2-design\.css['"]/)
    expect(uiIndex).not.toMatch(/import\s+['"]\.\/theme\//)
  })

  for (const theme of ['dark', 'light'] as const) {
    it(`${theme} 主题定义品牌渐变、8px 栅格、克制玻璃面板与命令面板令牌`, () => {
      const block = themeBlock(theme)
      expect(cssVar(block, '--ai-gradient-brand')).toContain('linear-gradient')
      expect(cssVar(block, '--ai-grid-unit')).toBe('8px')
      expect(cssVar(block, '--ai-glass-bg')).toMatch(/rgba?\(/)
      expect(cssVar(block, '--ai-indigo')).toMatch(/^#/)
      expect(cssVar(block, '--ai-cyan')).toMatch(/^#/)
      expect(cssVar(block, '--ai-cmd-item-height')).toBe('44px')
    })
  }

  it('8px 栅格令牌全部为 8 的整数倍，与 4px 基础步进兼容', () => {
    const block = themeBlock('dark')
    for (const name of [
      '--ai-grid-1',
      '--ai-grid-2',
      '--ai-grid-3',
      '--ai-grid-4',
      '--ai-grid-5',
      '--ai-grid-6',
      '--ai-grid-8',
    ]) {
      const value = cssVar(block, name)
      expect(value, `${name} 应为 px`).toMatch(/^\d+px$/)
      expect(Number.parseInt(value, 10) % 8, `${name} 应为 8 的整数倍`).toBe(0)
    }
  })

  it('提供可复用 AI 组件类：克制玻璃面板/渐变文字/品牌填充/骨架屏', () => {
    for (const cls of AI_CLASSES) {
      expect(aiCss, `缺少 ${cls}`).toContain(cls)
    }
  })

  it('AI 组件类只消费令牌，不写死十六进制色值', () => {
    for (const cls of AI_CLASSES) {
      const rule = ruleBlock(cls)
      expect(rule, `${cls} 出现硬编码色值`).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
    }
  })

  it('骨架屏动画走令牌缓动与 shimmer，可被全局 reduced-motion 守卫收敛', () => {
    const rule = ruleBlock('.ai-skeleton-line')
    expect(rule).toMatch(/animation:\s*ai-shimmer/)
    expect(rule).toMatch(/var\(--ai-ease-spring\)/)
    expect(aiCss).toMatch(/@keyframes\s+ai-shimmer/)
  })
})
