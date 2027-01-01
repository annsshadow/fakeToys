// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * s1 第二阶段：laiyipao/admin 内部布局 / 去重导航 / 登录与错误态 / 控件密度契约。
 *
 * 保护：①首帧同步 data-pct-embedded 标记与同源判定；②嵌入态保留子应用侧栏、
 * 顶栏与命令面板（用户反馈 m01876），不隐藏、不 inert；③登录与错误态收敛为统一实底骨架；
 * ④控件密度消费共享 --pct-* 令牌，不写裸颜色字面量或层级/降级标记。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { installPctTheme, type PctEnvelope } from '../src/theme/pctTheme'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const read = (p: string) => readFileSync(join(root, p), 'utf8')

const layoutCss = read('src/styles/pct-layout.css')
const mainTs = read('src/main.ts')
const shellVue = read('src/layouts/AdminLayout.vue')
const loginVue = read('src/views/LoginView.vue')
const errorVue = read('src/components/LoadErrorAlert.vue')
const tokensCss = read('src/styles/tokens.css')

function withParent(parent: unknown, fn: () => void) {
  const original = Object.getOwnPropertyDescriptor(window, 'parent')
  Object.defineProperty(window, 'parent', { value: parent, configurable: true })
  try {
    fn()
  } finally {
    if (original) Object.defineProperty(window, 'parent', original)
    else delete (window as unknown as Record<string, unknown>).parent
  }
}

describe('laiyipao/admin 嵌入态首帧几何', () => {
  it('installPctTheme 同步写入 data-pct-embedded，destroy 还原', () => {
    const embedded = installPctTheme({ embedded: true, storage: null })
    expect(document.documentElement.getAttribute('data-pct-embedded')).toBe('true')
    expect(embedded.embedded).toBe(true)
    embedded.destroy()
    expect(document.documentElement.hasAttribute('data-pct-embedded')).toBe(false)

    const standalone = installPctTheme({ embedded: false, storage: null })
    expect(document.documentElement.getAttribute('data-pct-embedded')).toBe('false')
    standalone.destroy()
  })

  it('未显式传参时按同源 iframe 判定，跨域父级按独立态处理', () => {
    const sent: PctEnvelope[] = []
    const sameOrigin = { postMessage: (d: unknown) => sent.push(d as PctEnvelope), location: { origin: window.location.origin } }
    withParent(sameOrigin, () => {
      const handle = installPctTheme({ storage: null })
      expect(handle.embedded).toBe(true)
      expect(document.documentElement.getAttribute('data-pct-embedded')).toBe('true')
      handle.destroy()
    })
    const crossOrigin = {
      postMessage: () => {},
      get location(): { origin: string } { throw new Error('cross-origin') },
    }
    withParent(crossOrigin, () => {
      const handle = installPctTheme({ storage: null })
      expect(handle.embedded).toBe(false)
      expect(document.documentElement.getAttribute('data-pct-embedded')).toBe('false')
      handle.destroy()
    })
  })

  it('pct-layout.css 在共享层之后同步引入，嵌入态保留侧栏顶栏并统一内容栅格', () => {
    expect(mainTs).toMatch(/import '\.\/styles\/pct-light\.css'\s*\nimport '\.\/styles\/pct-layout\.css'/)
    expect(layoutCss).not.toMatch(/:root\[data-pct-embedded="true"\][^{]*\{[^}]*display:\s*none/)
    expect(layoutCss).not.toMatch(/:root:not\(\[data-pct-embedded="true"\]\)/)
    expect(layoutCss).toMatch(/\.cmd-panel\s*\{[^}]*width:\s*var\(--pct-command-w\)/)
    expect(layoutCss).toMatch(/\.page\s*\{[^}]*max-width:\s*var\(--pct-content-max\)/)
    expect(layoutCss).toMatch(/\.el-button\s*\{[^}]*min-height:\s*var\(--pct-control-lg\)/)
    expect(layoutCss).toMatch(/\.el-input__wrapper[^{]*\{[^}]*min-height:\s*var\(--pct-control-lg\)/)
    expect(layoutCss).toMatch(/\.pct-error-state\s*\{[^}]*border: 1px solid var\(--pct-border-hairline\)/)
    const cssBody = layoutCss.replace(/\/\*[\s\S]*?\*\//g, '')
    expect(cssBody).not.toMatch(/!important|data-pct-tier|data-pct-material|data-pct-motion|data-pct-degrade|\bL[0-3]\b/)
    expect(cssBody).not.toMatch(/#[0-9a-fA-F]{3,8}\b|\brgba?\s*\(|\bhsla?\s*\(/)
  })

  it('嵌入态保留子应用侧栏、顶栏与命令面板入口，不绑定 inert', () => {
    expect(shellVue).not.toMatch(/\bpctEmbedded\b/)
    expect(shellVue).not.toMatch(/:inert=/)
    expect(shellVue).toMatch(/<el-aside[^>]*class="sidebar"/)
    expect(shellVue).toMatch(/<el-header class="topbar"/)
    expect(shellVue).toMatch(/function openPalette\(\) \{\s*lastFocused/)
    expect(shellVue).toMatch(/function onGlobalKeydown\(e: KeyboardEvent\) \{\s*if \(\(e\.ctrlKey \|\| e\.metaKey\)/)
  })
})

describe('laiyipao/admin 登录与错误态骨架', () => {
  it('登录页收敛为统一实底卡，移除独立橙色渐变与独立徽章', () => {
    expect(loginVue).toMatch(/class="pct-login"/)
    expect(loginVue).toMatch(/class="pct-login__card"/)
    expect(loginVue).toMatch(/--pct-surface-solid/)
    expect(loginVue).toMatch(/--pct-border-hairline/)
    expect(loginVue).toMatch(/--pct-accent-fill/)
    expect(loginVue).not.toMatch(/radial-gradient|--lyp-login-glow|\.login-card/)
    expect(loginVue).toContain('管理员登录')
    expect(loginVue).toContain('默认账号')
  })

  it('列表错误态统一为实底错误骨架并保留可读错误文案与重试', () => {
    expect(errorVue).toMatch(/class="pct-error-state load-error"/)
    expect(errorVue).toMatch(/pct-error-state__glyph--danger/)
    expect(errorVue).toMatch(/\$\{what \?\? '数据'\}加载失败：\$\{error\}/)
    expect(errorVue).toMatch(/@click="\$emit\('retry'\)"/)
    expect(layoutCss).toMatch(/\.pct-error-state__actions \.el-button[^{]*\{[^}]*min-height: var\(--pct-control-lg\)/)
  })

  it('保留既有 --lyp-* 品牌语义别名与 html.dark 纯 --pct-* 映射', () => {
    expect([...tokensCss.matchAll(/--lyp-[a-z0-9-]+\s*:/g)].length).toBeGreaterThanOrEqual(45)
    const mainCss = read('src/styles/main.css')
    const dark = mainCss.match(/html\.dark\s*\{([\s\S]*?)\n\}/)?.[1] ?? ''
    const decls = [...dark.matchAll(/--el-[a-z0-9-]+\s*:\s*([^;]+);/g)]
    expect(decls.length).toBeGreaterThanOrEqual(30)
    for (const [, value] of decls) expect(value.trim()).toMatch(/^var\(--pct-[a-z0-9-]+\)$/)
  })
})
