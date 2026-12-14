// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * C12 · a11y 门禁本体（axe-core + WCAG 2.2 AA）。
 *
 * Why：路线图把 r61/r107/r115 的零散 a11y 契约升级为可持续门禁；审计里三类已知违例
 * （焦点环 1.0 / 主按钮 1.67 / 暗色标题 1.37）在样式层反复回退。这里把「规则来源」
 * （axe-core 的 wcag2aa/wcag21aa/wcag22aa）与「项目像素基线」（修复后的色对）绑在一起，
 * CI 里任一违规都让进程非零退出。
 *
 * 运行：pnpm a11y:check（Node 24 原生剥离 TS 类型执行本文件）。
 */
import { JSDOM } from 'jsdom'
import axe from 'axe-core'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const WCAG_AA_TAGS = ['wcag2aa', 'wcag21aa', 'wcag22aa'] as const
const RULES = axe.getRules([...WCAG_AA_TAGS]).map((rule) => rule.ruleId)

/** 三处已被审计确认的违例 → 修复后的色对。compact 源文件里会有如下规范化字面量。 */
const PIXEL_BASELINE = {
  'focus-cta': { bg: '#070a10', fg: '#ff6b35', minRatio: 3 },
  'btn-primary': { bg: '#7a1f00', fg: '#ffffff', minRatio: 4.5 },
  'o2-title-dark': { bg: '#070a10', fg: '#e6edf3', minRatio: 4.5 },
} as const

type Pair = { bg: string; fg: string; minRatio: number }
type Scene = keyof typeof PIXEL_BASELINE

function srgb(c: number): number {
  const n = c / 255
  return n <= 0.03928 ? n / 12.92 : Math.pow((n + 0.055) / 1.055, 2.4)
}

function luminance(hex: string): number {
  const h = hex.replace('#', '')
  const full = h.length === 3 ? h.split('').map((c) => c + c).join('') : h
  return 0.2126 * srgb(parseInt(full.slice(0, 2), 16)) + 0.7152 * srgb(parseInt(full.slice(2, 4), 16)) + 0.0722 * srgb(parseInt(full.slice(4, 6), 16))
}

function contrast(fg: string, bg: string): number {
  const [hi, lo] = [luminance(fg), luminance(bg)].sort((a, b) => b - a)
  return (hi + 0.05) / (lo + 0.05)
}

function checkPixelBaseline(pair: Pair, scene: string): string[] {
  const ratio = contrast(pair.fg, pair.bg)
  return ratio >= pair.minRatio ? [] : [`${scene}: ${pair.fg} on ${pair.bg} = ${ratio.toFixed(2)}:1 < ${pair.minRatio}:1`]
}

function fixtureFor(scene: Scene): string {
  const p = PIXEL_BASELINE[scene]
  const text = scene === 'focus-cta' ? '继续探索' : scene === 'btn-primary' ? '立即开始' : '今日推荐'
  const tag = scene === 'o2-title-dark' ? 'h2' : 'button'
  return `<!doctype html><html lang="zh-CN"><head><meta charset="utf-8"><title>${scene}</title></head><body><main><${tag} class="${scene}" style="background:${p.bg};color:${p.fg}">${text}</${tag}></main></body></html>`
}

function readCommonCss(): string {
  // C12_E2E_CSS 仅供端到端回归测试注入临时 CSS；正常 CI 不设置该变量。
  return readFileSync(process.env.C12_E2E_CSS ?? join(dirname(fileURLToPath(import.meta.url)), 'common.css'), 'utf8')
}

/** 样式层不变量：修复色必须在 common.css 里真实存在，避免只改门禁常量造成“假绿”。 */
function checkStylesheet(css: string): string[] {
  const errors: string[] = []
  const btnIdx = css.indexOf('.btn-primary {')
  const btn = btnIdx < 0 ? '' : css.slice(btnIdx, btnIdx + 400)
  if (!/background:\s*#7a1f00/.test(btn) && !/--cta-solid:\s*#7a1f00/.test(css))
    errors.push('.btn-primary: 须用 #7a1f00 深底（或 --cta-solid 令牌）替换 1.67 的渐变')
  if (!/\.o2-title-dark\s*\{[^}]*color:\s*var\(--text\)[^}]*background:\s*var\(--bg\)/s.test(css))
    errors.push('.o2-title-dark: 须用 --text on --bg 替换 1.37 的深字深底')
  const ring = css.match(/:where\(a,\s*button,\s*input,\s*textarea,\s*select,\s*\[tabindex\]\):focus-visible\s*\{[^}]*\}/)?.[0] ?? ''
  if (!ring.includes('box-shadow: 0 0 0 2rpx rgba(7, 10, 16, 0.85)'))
    errors.push(':focus-visible: 须加 rgba(7,10,16,.85) 深色双描边，避免 accent 环落在 accent 底上 1.0')
  return errors
}

async function run(): Promise<number> {
  const failures: string[] = []
  failures.push(...checkStylesheet(readCommonCss()))

  for (const [scene, pair] of Object.entries(PIXEL_BASELINE) as [Scene, Pair][]) {
    failures.push(...checkPixelBaseline(pair, scene))
    const dom = new JSDOM(fixtureFor(scene), { pretendToBeVisual: true, runScripts: 'outside-only' })
    dom.window.eval(axe.source)
    const result = await dom.window.axe.run(dom.window.document, {
      runOnly: { type: 'tag', values: [...WCAG_AA_TAGS] },
      rules: Object.fromEntries(RULES.map((ruleId) => [ruleId, { enabled: true }])),
    })
    for (const violation of result.violations)
      failures.push(`${scene}: axe ${violation.id} (${violation.impact ?? 'unknown'}) ×${violation.nodes.length}`)
    dom.window.close()
  }

  if (failures.length > 0) {
    console.error('[a11y-gate] FAILED (' + failures.length + ')')
    for (const f of failures) console.error('  - ' + f)
    process.exitCode = 1
    return 1
  }
  console.log(`[a11y-gate] OK · ${RULES.length} WCAG 2.2 AA rules · 3 fixed scenes`)
  return 0
}

void run()
