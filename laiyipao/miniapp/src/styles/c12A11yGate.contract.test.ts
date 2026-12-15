// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * C12 a11y 门禁契约（test-first RED）
 * 验收：①axe-core 门禁在 CI 可跑；②三类已知违例（焦点 1.0 / 主按钮 1.67 /
 * 暗色标题 1.37）有修复与回归；③r61/r107/r115 不回退。
 *
 * 门禁本体是 src/styles/a11yGate.ts（纯 node 脚本），测试真实读它的源码与
 * package.json / pnpm-lock.yaml，禁止内嵌实现。
 */
import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const here = dirname(fileURLToPath(import.meta.url))
const srcRoot = join(here, '..')
const miniappRoot = join(srcRoot, '..')
const read = (rel: string): string => readFileSync(join(srcRoot, rel), 'utf8')
const compact = (s: string): string => s.replace(/\s+/g, '')

function rgb(hex: string) {
  const h = hex.startsWith('#') ? hex.slice(1) : hex
  return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16) / 255)
}
function lum(hex: string) {
  const c = rgb(hex).map((v) => (v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)))
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}
function contrast(a: string, b: string) {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}
function token(css: string, name: string): string {
  const m = css.match(new RegExp(name + ':\\s*(#[0-9a-fA-F]{6})\\s*;'))
  if (!m) throw new Error('tokens.css 缺少 ' + name)
  return m[1].toLowerCase()
}
function cssBlock(src: string, selector: string): string {
  const anchor = selector + ' {'
  const i = src.indexOf(anchor)
  if (i < 0) return ''
  const open = src.indexOf('{', i)
  const close = src.indexOf('}', open)
  return open < 0 || close < 0 ? '' : src.slice(open, close + 1)
}

const pkg = JSON.parse(readFileSync(join(miniappRoot, 'package.json'), 'utf8')) as {
  scripts?: Record<string, string>
  devDependencies?: Record<string, string>
  dependencies?: Record<string, string>
}
const lock = readFileSync(join(miniappRoot, 'pnpm-lock.yaml'), 'utf8')
const tokens = read('styles/tokens.css')
const common = read('styles/common.css')
const gate = (() => { try { return read('styles/a11yGate.ts') } catch { return '' } })()

describe('C12 a11y 门禁（axe-core + WCAG 2.2）', () => {
  it('G1: axe-core 作为 devDependency 落盘且 pnpm-lock.yaml 收录', () => {
    const version = pkg.devDependencies?.['axe-core'] ?? pkg.dependencies?.['axe-core']
    expect(version, 'package.json 缺少 axe-core').toBeTruthy()
    expect(lock, 'pnpm-lock.yaml 未收录 axe-core@' + version).toContain('axe-core@' + version)
  })

  it('G2: CI 可跑的 a11y:check 脚本调用 src/styles/a11yGate.ts', () => {
    expect(pkg.scripts?.['a11y:check'], 'package.json 缺少 a11y:check 脚本').toBeTruthy()
    expect(pkg.scripts!['a11y:check'], '脚本必须调用门禁本体').toContain('src/styles/a11yGate.ts')
  })

  it('G3: 门禁用 axe-core 的 axe.run 跑 WCAG 2.2 规则并让违例非零退出', () => {
    expect(gate, '门禁须 import axe-core').toMatch(/from\s+['"]axe-core['"]|require\(\s*['"]axe-core['"]\s*\)/)
    expect(gate, '门禁须调用 axe.run').toContain('axe.run')
    for (const tag of ['wcag2aa', 'wcag21aa', 'wcag22aa'])
      expect(gate, '门禁须覆盖 ' + tag).toContain(tag)
    expect(gate, '门禁须在违例时设置非零退出码').toMatch(/exitCode\s*=\s*1/)
  })

  it('G4: 门禁覆盖三类已知违例并钉住修复后的对比色', () => {
    for (const s of ['focus-cta', 'btn-primary', 'o2-title-dark'])
      expect(gate, '门禁缺 ' + s + ' 场景').toContain(s)
    expect(compact(gate), '主按钮修复色组合须为 #ffffff on #7a1f00').toContain("bg:'#7a1f00',fg:'#ffffff'")
    expect(compact(gate), '暗色标题修复色组合须为 --text(#e6edf3) on --bg(#070a10)').toContain("bg:'#070a10',fg:'#e6edf3'")
  })

  it('G5: 主按钮白字对深底 ≥4.5:1（修 line 226 的 1.67）', () => {
    const rule = cssBlock(common, '.btn-primary')
    expect(rule, '.btn-primary 块缺失').not.toBe('')
    expect(rule, '主按钮文字必须是白字').toMatch(/color:\s*#(fff|ffffff)\s*;/)
    expect(contrast('#ffffff', '#7a1f00'), 'white on deep-rust').toBeGreaterThanOrEqual(4.5)
    expect(common, '深底背景须落在 .btn-primary 或 :root 令牌里').toMatch(/#7a1f00|--cta-solid/)
  })

  it('G6: 暗色标题不吃暗底（修 line 227 的 1.37）', () => {
    const rule = cssBlock(common, '.o2-title-dark')
    expect(rule, '.o2-title-dark 块缺失').not.toBe('')
    expect(compact(rule), '暗色标题前景须用 --text').toContain('color:var(--text)')
    expect(compact(rule), '暗色标题背景须用 --bg').toContain('background:var(--bg)')
    expect(contrast(token(tokens, '--text'), token(tokens, '--bg')), '--text on --bg').toBeGreaterThanOrEqual(4.5)
  })

  it('G7: 焦点环在 accent 底上不再 1.0（修 line 226 的 focus-cta）', () => {
    const m = common.match(/:where\(a,\s*button,\s*input,\s*textarea,\s*select,\s*\[tabindex\]\):focus-visible\s*\{[^}]*\}/)
    expect(m?.[0] ?? '', '焦点环块缺失').not.toBe('')
    expect(m![0], '焦点环须加深色双描边，避免同色环落在同色底上').toContain('box-shadow: 0 0 0 2rpx rgba(7, 10, 16, 0.85)')
    expect(contrast(token(tokens, '--accent'), token(tokens, '--bg')), 'accent ring on page').toBeGreaterThanOrEqual(3)
  })

  it('G8: r61/r107/r115 契约源码保持', () => {
    const main = read('main.ts')
    expect(main).toContain("app.directive('aria-native'")
    // 指令实现在 directives/ariaNative.ts（main.ts 只负责注册；测试 setup 注册同一份）。
    expect(read('directives/ariaNative.ts')).toContain("querySelector('input.uni-input-input')")
    for (const rel of [
      'styles/r61FormA11y.contract.test.ts',
      'styles/r107FormErrorA11y.contract.test.ts',
      'styles/r115LoginInputError.contract.test.ts',
    ]) {
      const src = read(rel)
      if (rel.includes('r115')) {
        // R115 是登录错误态红框契约：它验证 aria-invalid/describedby，不含 aria-label。
        expect(src, rel + ' 丢 R115 错误框锚点').toContain('--bad: #ff7b72')
      } else {
        expect(src, rel + ' 丢 aria-label').toContain('aria-label')
      }
      expect(src, rel + ' 丢版本锚点').toContain('--lyp-token-version: lyp-tokens-v1')
    }
  })
})
