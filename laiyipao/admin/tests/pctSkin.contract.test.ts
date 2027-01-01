// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t12：admin 全构件共享 GLASS 皮肤与满档特效接入契约。
 * 钉死同步层顺序、根容器 pct-ui、html.dark 的 --el-* 纯 --pct-* 映射、
 * 品牌语义与 CSP 不变、异步 FX 加载器调用。
 */
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const shared = join(root, '..', '..', 'packages', 'shared-pc-theme')
const read = (p: string) => readFileSync(p, 'utf8')

const html = read(join(root, 'index.html'))
const main = read(join(root, 'src', 'main.ts'))
const mainCss = read(join(root, 'src', 'styles', 'main.css'))
const lightCss = read(join(root, 'src', 'styles', 'pct-light.css'))

describe('admin 共享构件皮肤（t12）', () => {
  it('根容器挂 pct-ui 且 CSP meta 逐字不变', () => {
    expect(html).toMatch(/<div id="app" class="pct-ui"><\/div>/)
    expect(html).toContain(
      'content="default-src \'self\'; script-src \'self\'; style-src \'self\' \'unsafe-inline\'; img-src \'self\' data: blob:; font-src \'self\' data:; connect-src \'self\' https:"',
    )
    expect(html.replace(/<!--[\s\S]*?-->/g, '')).not.toMatch(/frame-ancestors/)
  })

  it('同步引入四层共享生成物并按序调用 loadPctFx', () => {
    const layers = [
      '../../../packages/shared-pc-theme/tokens/tokens.css',
      '../../../packages/shared-pc-theme/effects/pc-glass.css',
      '../../../packages/shared-pc-theme/effects/effects.css',
      '../../../packages/shared-pc-theme/components/pct.css',
      '../../../packages/shared-pc-theme/adapters/laiyipao/theme.css',
      './styles/pct-light.css',
    ]
    let cursor = -1
    for (const layer of layers) {
      const at = main.indexOf(`'${layer}'`)
      expect(at, `缺少同步层 ${layer}`).toBeGreaterThan(cursor)
      cursor = at
    }
    expect(main).toMatch(/import \{ loadPctFx \} from '\.\.\/\.\.\/\.\.\/packages\/shared-pc-theme\/fx\/loader\.js'/)
    expect(main).toMatch(/^loadPctFx\(\)$/m)
    expect(read(join(root, 'src', '@shared-pc-theme.d.ts'))).toMatch(/export function loadPctFx/)
  })

  it('html.dark 的结构性 --el-* 全部映射为纯 var(--pct-*)，品牌语义不变', () => {
    const dark = mainCss.match(/html\.dark\s*\{([\s\S]*?)\n\}/)?.[1] ?? ''
    expect(dark.length).toBeGreaterThan(200)
    const decls = [...dark.matchAll(/(--el-[a-z0-9-]+)\s*:\s*([^;]+);/g)]
    expect(decls.length).toBeGreaterThanOrEqual(30)
    for (const [, name, value] of decls) {
      const trimmed = value.trim()
      expect(trimmed, `${name} 必须为纯 var(--pct-*) 映射`).toMatch(/^var\(--pct-[a-z0-9-]+\)$/)
    }
    for (const brand of ['--el-fire', '--el-ice', '--el-lightning', '--el-corrosion', '--el-kinetic']) {
      expect(read(join(root, 'src', 'styles', 'tokens.css')), `${brand} 品牌语义须保留`).toContain(brand)
    }
    expect(lightCss).toMatch(/--lyp-/)
  })

  it('共享生成物包含全构件与满档 FX 层', () => {
    const components = read(join(shared, 'components', 'pct.css'))
    const fx = read(join(shared, 'fx', 'pct-fx.css'))
    const ui = read(join(shared, 'fx', 'pct-ui.css'))
    for (const cls of ['.pct-card', '.pct-icon-btn', '.pct-table', '.pct-tabs', '.pct-dialog', '.pct-input', '.pct-pill', '.pct-skeleton']) {
      expect(components, cls).toContain(cls)
    }
    for (const cls of ['.pct-btn', '.pct-tilt', '.pct-glow-border', '.pct-progress-glow']) {
      expect(fx, cls).toContain(cls)
    }
    expect(read(join(shared, 'effects', 'pc-glass.css'))).toContain('.pct-aurora')
    expect(fx).toContain('.pct-grid-veil')
    expect(ui).toMatch(/\.pct-ui\s*\{[^}]*--el-[a-z0-9-]+:\s*var\(--pct-/)
    expect(read(join(shared, 'fx', 'loader.js'))).toMatch(/pct-fx\.css/)
    expect(read(join(shared, 'fx', 'loader.js'))).toMatch(/pct-ui\.css/)
  })
})
