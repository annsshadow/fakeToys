// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * s1 第二阶段：laiyipao/miniapp H5 内部布局 / 去重导航 / 登录与错误态 / 触控密度契约。
 *
 * 保护：①首帧 data-pct-embedded 同源判定与隐藏返回主壳入口；②480px 居中内容与
 * 实底卡片 / 44px 触控下限；③登录与错误态统一骨架；④仅消费已验收 --pct-* 键，
 * 不引入 L0–L3、降级 UI 或裸颜色字面量。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { installPctH5Theme, type PctEnvelope } from '../theme/pctH5'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const sharedRoot = join(root, '..', '..', '..', 'packages', 'shared-pc-theme')
const read = (p: string) => readFileSync(join(root, p), 'utf8')

const mainTs = read('main.ts')
const h5ThemeTs = read('theme/pctH5.ts')
const layoutCss = read('styles/pct-h5-layout.css')
const tokensH5 = readFileSync(join(sharedRoot, 'tokens', 'tokens.h5.css'), 'utf8')
const loginVue = read('pages/login/login.vue')
const errorCard = read('components/LoadErrorCard.vue')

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

describe('laiyipao/miniapp H5 嵌入态与去重导航', () => {
  it('同源 iframe 写入 data-pct-embedded（返回入口由 CSS 隐藏）；跨域按独立态', () => {
    const sent: PctEnvelope[] = []
    const same = { postMessage: (d: unknown) => sent.push(d as PctEnvelope), location: { origin: window.location.origin } }
    withParent(same, () => {
      const handle = installPctH5Theme({ storage: null })
      expect(handle.embedded).toBe(true)
      expect(document.documentElement.getAttribute('data-pct-embedded')).toBe('true')
      expect(document.getElementById('pct-return-shell')).not.toBeNull()
      handle.destroy()
      expect(document.documentElement.hasAttribute('data-pct-embedded')).toBe(false)
    })

    const cross = {
      postMessage: () => {},
      get location(): { origin: string } { throw new Error('cross-origin') },
    }
    withParent(cross, () => {
      const handle = installPctH5Theme({ storage: null })
      expect(handle.embedded).toBe(false)
      expect(document.documentElement.getAttribute('data-pct-embedded')).toBe('false')
      expect(document.getElementById('pct-return-shell')).not.toBeNull()
      handle.destroy()
    })
  })

  it('显式 embedded:false 时仍展示返回主壳入口并写入 data-pct-embedded=false', () => {
    const handle = installPctH5Theme({ embedded: false, storage: null })
    expect(document.documentElement.getAttribute('data-pct-embedded')).toBe('false')
    expect(document.getElementById('pct-return-shell')).not.toBeNull()
    handle.destroy()
  })

  it('嵌入态 CSS 隐藏返回主壳按钮，布局层在组件层之后同步引入', () => {
    expect(mainTs).toMatch(/import '\.\/styles\/pct-h5-components\.css'\s*\nimport '\.\/styles\/pct-h5-layout\.css'/)
    expect(layoutCss).toMatch(/:root\[data-pct-embedded="true"\]\s+\.pct-return-shell\s*\{\s*display:\s*none/)
    expect(h5ThemeTs).toMatch(/root\.setAttribute\('data-pct-embedded', embedded \? 'true' : 'false'\)/)
    expect(h5ThemeTs).toMatch(/if \(embedded\)/)
  })
})

describe('laiyipao/miniapp H5 栅格、密度与统一骨架', () => {
  it('480px 居中列、实底卡片、44px 触控下限且不新增令牌或裸颜色', () => {
    expect(layoutCss).toMatch(/\.page-root\s*\{[^}]*max-width:\s*480px[^}]*margin:\s*0 auto/)
    expect(layoutCss).toMatch(/\.pad\s*\{[^}]*padding:\s*24px 16px 32px/)
    expect(layoutCss).toMatch(/\.card,\s*\.pct-card\s*\{[^}]*background:\s*var\(--pct-surface-solid\)/)
    expect(layoutCss).toMatch(/\.inp,[\s\S]*?min-height:\s*44px/)
    expect(layoutCss).toMatch(/\.btn,[\s\S]*?min-height:\s*44px/)
    expect(layoutCss).toMatch(/\.pct-h5-error\s*\{[^}]*padding:\s*20px/)
    expect(layoutCss).not.toMatch(/--pct-[a-z0-9-]+\s*:/) // 不新增业务令牌
    const cssBody = layoutCss.replace(/\/\*[\s\S]*?\*\//g, '')
    expect(cssBody).not.toMatch(/!important|data-pct-tier|data-pct-material|data-pct-motion|data-pct-degrade|\bL[0-3]\b/)
    expect(cssBody).not.toMatch(/#[0-9a-fA-F]{3,8}\b|\brgba?\s*\(|\bhsla?\s*\(/)
    for (const [, key] of cssBody.matchAll(/var\((--pct-[a-z0-9-]+)\)/g)) {
      expect(tokensH5, `tokens.h5.css 缺少 ${key}`).toMatch(new RegExp(`${key}\\s*:`))
    }
  })

  it('登录页收敛为统一窄屏骨架并保留表单语义与 ≥44px 输入', () => {
    expect(loginVue).toMatch(/class="page-root pct-h5-login"/)
    expect(loginVue).toMatch(/class="pct-h5-login__brand"/)
    expect(loginVue).toMatch(/class="pct-h5-login__head"/)
    expect(loginVue).toMatch(/class="card pct-h5-login__card"/)
    expect(loginVue).toMatch(/--pct-surface-solid/)
    expect(loginVue).toMatch(/min-height:\s*88rpx/)
    expect(loginVue).toMatch(/class="btn btn-primary"/)
    expect(loginVue).toMatch(/role="alert"/)
    expect(loginVue).not.toMatch(/--accent-grad|128rpx|login-hero/)
    expect(loginVue).toContain('欢迎回来')
    expect(loginVue).toContain('请填写用户名与口令')
  })

  it('LoadErrorCard 收敛到统一错误态并保留可聚焦重试', () => {
    expect(errorCard).toMatch(/class="[^"]*pct-h5-error"/)
    expect(errorCard).toMatch(/pct-h5-error__glyph/)
    expect(errorCard).toMatch(/aria-label="重试加载"/)
    expect(errorCard).toMatch(/min-height:\s*44px/)
    expect(errorCard).toMatch(/var\(--pct-accent-soft\)/)
    expect(errorCard).toMatch(/role="alert"/)
  })
})
