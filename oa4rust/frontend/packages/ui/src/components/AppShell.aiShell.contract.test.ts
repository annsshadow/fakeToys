// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R300 B1 AI 应用外壳契约：只保留无法从 DOM 行为观测的样式令牌断言。
 * 侧栏/顶栏/命令面板/主题/全局搜索的 DOM 与键盘行为已迁移到
 * AppShell.aiShell.behavior.test.ts（真挂载 AppShell 后驱动交互）。
 *
 * 保留理由：jsdom 不计算 scoped CSS，也不会解析 var(--ai-*) 自定义属性，
 * 令牌是否被消费只能做源码断言；这些断言描述的是静态样式而不是运行时行为。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'AppShell.vue'), 'utf8')

describe('R300 B1 PC AI 应用外壳契约（样式令牌）', () => {
  it('侧栏品牌与激活导航消费 AI 渐变令牌', () => {
    expect(source).toMatch(/\.logo-icon\s*\{[^}]*background:\s*var\(--ai-gradient-brand\)/)
    expect(source).toMatch(/\.nav-item\.active\s*\{[^}]*var\(--ai-gradient-surface\)/)
  })

  it('命令面板与主题切换消费 AI 尺寸/动效令牌', () => {
    expect(source).toContain('var(--ai-cmd-width)')
    expect(source).toContain('var(--ai-cmd-item-height)')
    expect(source).toContain('var(--ai-cmd-backdrop)')
    expect(source).toContain('var(--ai-shadow-3)')
    expect(source).toMatch(/\.theme-toggle[\s\S]*?var\(--ai-motion-fast\)[\s\S]*?var\(--ai-ease-spring\)/)
  })
})
