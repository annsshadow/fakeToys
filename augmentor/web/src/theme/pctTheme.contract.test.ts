// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 统一 GLASS 样式与主题适配器守卫（t6）：
 * - 业务源码零内联 style={{ 与零硬编码色值，全部收敛到 --pct-* 共享令牌
 * - 适配器 CSS 仅使用 .pct-aug-* 类名与 --pct-* 自定义属性，无降级档位 UI
 * - main.tsx 按共享包约定顺序加载公共层 CSS 并挂载 PctThemeProvider
 * - AntD ConfigProvider token 源自共享 tokens.json，并可反向同步 --pct-*
 * - QualityChart 不写死图表色，按运行时令牌解析
 */
import fs from 'node:fs'
import path from 'node:path'
import { describe, expect, it } from 'vitest'
import rawTokens from '../../../../packages/shared-pc-theme/tokens/tokens.json'
import {
  applyAugmentorPctTokens,
  pctTokensFromAnt,
} from '../../../../packages/shared-pc-theme/adapters/augmentor/theme.ts'
import {
  loadPctFx,
  disposePctFx,
  setPctFxPaused,
} from '../../../../packages/shared-pc-theme/fx/loader.js'
import '../../../../packages/shared-pc-theme/theme-init.js'
import { PCT_SCENE, antdThemeConfig, pctChartColor } from './pctTheme'

const ROOT = process.cwd()
const SRC = path.join(ROOT, 'src')

function walk(dir: string): string[] {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name)
    return entry.isDirectory() ? walk(full) : [full]
  })
}

const sourceFiles = walk(SRC).filter((f) => /\.(ts|tsx|css)$/.test(f) && !/\.(test|spec)\./.test(f))
const read = (rel: string) => fs.readFileSync(path.join(ROOT, rel), 'utf8')

describe('augmentor/web 统一 GLASS 样式收敛守卫', () => {
  it('业务源码没有内联 style={{ 与硬编码颜色字面量', () => {
    const tsxFiles = sourceFiles.filter((f) => /\.(ts|tsx)$/.test(f))
    expect(tsxFiles.length).toBeGreaterThan(0)
    const inline = tsxFiles.filter((f) => /style=\{\{/.test(fs.readFileSync(f, 'utf8')))
    expect(inline.map((f) => path.relative(ROOT, f))).toEqual([])

    const hex = tsxFiles.filter((f) =>
      /#[0-9a-fA-F]{3,8}\b|\brgba?\s*\(|\bhsla?\s*\(/.test(fs.readFileSync(f, 'utf8')),
    )
    expect(hex.map((f) => path.relative(ROOT, f))).toEqual([])
  })

  it('适配器 CSS 仅使用 --pct-* 自定义属性、.pct-aug-* 类名，无降级档位开关', () => {
    for (const file of sourceFiles.filter((f) => f.endsWith('.css'))) {
      const css = fs.readFileSync(file, 'utf8')
      const customProps = [...css.matchAll(/--[a-zA-Z0-9-]+\s*:/g)].map((m) =>
        m[0].split(':')[0].trim(),
      )
      expect(customProps.every((p) => p.startsWith('--pct-'))).toBe(true)
      expect(css).not.toMatch(/!important|\brpx\b|data-pct-(tier|material)/)
    }
    const augCss = read('src/theme/pct.css')
    const classSelectors = [...augCss.matchAll(/^\.([\w-]+)\s*\{/gm)].map((m) => m[1])
    expect(classSelectors.length).toBeGreaterThan(0)
    expect(classSelectors.every((c) => c.startsWith('pct-aug-'))).toBe(true)
    expect(augCss).not.toMatch(/#[0-9a-fA-F]{3,8}\b|\brgba?\s*\(/)

    // 每个生成的类名都被业务源码引用，且业务引用的 .pct-aug-* 都已定义（无死样式/悬空类）
    const referenced = new Set(
      sourceFiles
        .filter((f) => /\.(ts|tsx)$/.test(f))
        .flatMap((f) =>
          [...fs.readFileSync(f, 'utf8').matchAll(/pct-aug-[\w-]+/g)].map((m) => m[0]),
        ),
    )
    const defined = new Set(classSelectors)
    expect([...referenced].filter((c) => !defined.has(c))).toEqual([])
    expect([...defined].filter((c) => !referenced.has(c))).toEqual([])
  })

  it('main.tsx 按共享层顺序加载 CSS 并挂载 PctThemeProvider', () => {
    const main = read('src/main.tsx')
    const order = [
      './index.css',
      '../../../packages/shared-pc-theme/tokens/tokens.css',
      '../../../packages/shared-pc-theme/effects/pc-glass.css',
      '../../../packages/shared-pc-theme/effects/effects.css',
      '../../../packages/shared-pc-theme/components/pct.css',
      './theme/pct.css',
    ]
    const positions = order.map((p) => main.indexOf(`'${p}'`))
    expect(positions.every((p) => p >= 0)).toBe(true)
    expect(positions).toEqual([...positions].sort((a, b) => a - b))
    expect(main).toContain('<PctThemeProvider>')
    expect(read('src/index.css')).toContain('var(--pct-font-sans)')
  })

  it('AntD ConfigProvider token 源自共享 tokens.json 且共享适配器反向同步 --pct-*', () => {
    const groups = rawTokens.groups as unknown as Array<{
      id: string
      props: Record<string, string>
    }>
    const semantic = (mode: string) => groups.find((g) => g.id === `semantic.${mode}`)?.props ?? {}
    const scene = (mode: string) =>
      groups.find((g) => g.id === `scene.${mode}.${PCT_SCENE}`)?.props ?? {}

    for (const mode of ['dark', 'light'] as const) {
      const root = document.documentElement
      window.PctTheme?.applyTheme(root, { theme: mode, scene: PCT_SCENE })
      for (const [name, value] of Object.entries({
        ...semantic(mode),
        ...scene(mode),
        '--pct-font-sans': 'Inter, sans-serif',
        '--pct-fs-base': '14px',
        '--pct-radius-md': '12px',
      })) {
        root.style.setProperty(name, value)
      }
      const cfg = antdThemeConfig(mode)
      const tok = cfg.token as Record<string, string | number>
      expect(tok.fontFamily).toBe('Inter, sans-serif')
      expect(tok.fontSize).toBe(14)
      expect(tok.borderRadius).toBe(12)
      expect(tok.colorPrimary).toBe(scene(mode)['--pct-accent-fill'])
      expect(tok.colorPrimaryHover).toBe(scene(mode)['--pct-accent-hover'])
      expect(tok.colorBgContainer).toBe(semantic(mode)['--pct-surface'])
      expect(tok.colorText).toBe(semantic(mode)['--pct-text-primary'])
      expect(tok.colorError).toBe(semantic(mode)['--pct-danger'])
      expect(tok.colorSuccess).toBe(semantic(mode)['--pct-success'])
      expect(tok.colorWarning).toBe(semantic(mode)['--pct-warning'])
      expect(tok.colorBorder).toBe(semantic(mode)['--pct-border-control'])
      root.removeAttribute('style')
    }
    document.documentElement.removeAttribute('data-pct-theme')
    document.documentElement.removeAttribute('data-pct-scene')

    const root = document.documentElement
    const token = { colorPrimary: '#1677FF', colorBgContainer: '#161B27', colorError: '#FF4D4F' }
    const written = applyAugmentorPctTokens(token, root)
    expect(written.length).toBeGreaterThan(0)
    expect(written.every((k) => k.startsWith('--pct-'))).toBe(true)
    expect(root.style.getPropertyValue('--pct-accent-fill')).toBe('#1677FF')
    expect(root.style.getPropertyValue('--pct-surface')).toBe('#161B27')
    expect(pctTokensFromAnt(token)['--pct-danger']).toBe('#FF4D4F')
    root.removeAttribute('style')
    const provider = read('src/theme/PctThemeProvider.tsx')
    expect(provider).toContain(
      "import('../../../../packages/shared-pc-theme/adapters/augmentor/theme.ts')",
    )
  })

  it('共享 theme-init.js 的 pct-shell v1 协议已就位，QualityChart 不写死图表色', () => {
    expect(window.PctTheme?.PROTOCOL).toBe('pct-shell')
    expect(window.PctTheme?.VERSION).toBe(1)
    expect(typeof window.PctTheme?.createThemeSync).toBe('function')
    const provider = read('src/theme/PctThemeProvider.tsx')
    expect(provider).toContain('applyMode(readInitialMode())')
    expect(provider.indexOf('applyMode(')).toBeLessThan(provider.indexOf('antdThemeConfig(mode)'))
    const root = document.documentElement
    root.style.setProperty('--pct-accent-fill', 'rgb(1, 2, 3)')
    expect(pctChartColor()).toBe('rgb(1, 2, 3)')
    root.removeAttribute('style')
    expect(read('src/components/QualityChart.tsx')).toContain("pctChartColor('--pct-accent-fill')")
    expect(read('src/components/QualityChart.tsx')).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
  })

  it('全构件统一皮肤与满档特效已接入根容器、AntD 构件和关键承载面', () => {
    expect(read('index.html')).toMatch(/<body class="pct-ui">/)
    const main = read('src/main.tsx')
    expect(main).toContain(
      "import { loadPctFx } from '../../../packages/shared-pc-theme/fx/loader.js'",
    )
    expect(main).toContain('loadPctFx()')

    // 共享 fx/pct-ui.css 提供 .pct-ui 作用域下的 AntD 构件级皮肤
    const uiCss = fs.readFileSync(
      path.join(ROOT, '../../packages/shared-pc-theme/fx/pct-ui.css'),
      'utf8',
    )
    for (const sel of [
      '.ant-card',
      '.ant-modal',
      '.ant-drawer',
      '.ant-btn',
      '.ant-table',
      '.ant-input',
      '.ant-tabs',
      '.ant-alert',
    ]) {
      expect(uiCss).toContain(`.pct-ui ${sel}`)
    }

    expect(read('src/App.tsx')).toMatch(/pct-aug-content-panel pct-card pct-reveal/)
    expect(read('src/App.tsx')).toContain('pct-glow-border')
    expect(read('src/components/QualityChart.tsx')).toContain('pct-chart-wrap')
    expect(read('src/pages/Dashboard.tsx')).toContain('pct-spotlight')

    // 运行时 loader 注入 pct-fx.css + pct-ui.css 并挂载指针聚光行为
    const originalMatchMedia = window.matchMedia
    window.matchMedia = ((query: string) => ({
      matches: query.includes('hover: hover'),
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    })) as unknown as typeof window.matchMedia
    try {
      void loadPctFx({ document, eager: true, fxCss: 'data:,', uiCss: 'data:,' })
      expect(document.querySelector('link[data-pct-fx="fx"]')).not.toBeNull()
      expect(document.querySelector('link[data-pct-fx="ui"]')).not.toBeNull()
      expect(document.querySelector('#pct-atmos.pct-atmos')).not.toBeNull()
      expect(document.querySelectorAll('canvas').length).toBe(1)
      expect(setPctFxPaused(true)).toBe(true)
      expect(setPctFxPaused(false)).toBe(false)
      const spotlight = document.createElement('div')
      spotlight.className = 'pct-spotlight'
      spotlight.getBoundingClientRect = () =>
        ({ left: 10, top: 20, width: 200, height: 100 }) as DOMRect
      document.body.appendChild(spotlight)
      // 用带坐标的 pointermove 从聚光卡冒泡到 document，验证聚光坐标写入
      spotlight.dispatchEvent(
        new MouseEvent('pointermove', { clientX: 60, clientY: 50, bubbles: true }),
      )
      expect(spotlight.style.getPropertyValue('--pct-mx')).toBe('50px')
      expect(spotlight.style.getPropertyValue('--pct-my')).toBe('30px')
      spotlight.remove()
    } finally {
      disposePctFx()
      document.querySelectorAll('link[data-pct-fx]').forEach((el) => el.remove())
      window.matchMedia = originalMatchMedia
    }
  })
})
