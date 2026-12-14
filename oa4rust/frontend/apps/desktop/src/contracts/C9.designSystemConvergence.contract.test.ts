// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * C9 设计系统四层收敛契约（路线图 Next#13）。
 * 收敛目标：o2-design.css 是桌面端唯一令牌源；空 Naive UI Provider 与桌面端 UnoCSS 空转插件移除；
 * Tailwind 仅保留 @import "tailwindcss" + @theme 的令牌编译能力；o2-* 引用不回退。
 * 反证：重新塞回 NConfigProvider / UnoCSS()、删掉 @theme 令牌或 o2-* 类名，对应断言必失守。
 */
import { readFileSync, readdirSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const APP = resolve(import.meta.dirname, '..')
const read = (p: string) => readFileSync(resolve(APP, p), 'utf8')
const css = () => read('styles/o2-design.css')
const main = () => read('main.ts')
const vite = () => readFileSync(resolve(APP, '../vite.config.ts'), 'utf8')
const desktopPkg = () => readFileSync(resolve(APP, '../package.json'), 'utf8')

function walk(dir: string): string[] {
  return readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = join(dir, e.name)
    return e.isDirectory() ? walk(p) : e.name.endsWith('.vue') ? [p] : []
  })
}

const vueSources = () =>
  walk(APP)
    .map((p) => readFileSync(p, 'utf8'))
    .join('\n')

describe('C9 设计系统四层收敛', () => {
  describe('① 令牌唯一来源', () => {
    it('o2-design.css 用 @import tailwindcss + @theme + :root 单层定义全部桌面令牌', () => {
      const t = css()
      expect(t).toContain('@import "tailwindcss";')
      expect(t.indexOf('@import "tailwindcss";')).toBeLessThan(t.indexOf('@theme {'))
      expect(t).toContain('@theme {')
      for (const k of [
        '--color-canvas',
        '--color-surface',
        '--color-surface-2',
        '--color-ink',
        '--color-brand',
        '--color-brand-strong',
        '--color-brand-soft',
        '--color-success',
        '--color-danger',
      ]) {
        expect(t, `@theme 缺令牌 ${k}`).toContain(`${k}:`)
      }
      expect(t).toContain(':root {')
      for (const k of [
        '--canvas',
        '--surface',
        '--ink',
        '--brand',
        '--brand-strong',
        '--brand-soft',
        '--success',
        '--danger',
      ]) {
        expect(t, `:root 缺语义别名 ${k}`).toContain(`${k}:`)
      }
      expect(t).toContain('@layer base {')
    })

    it('o2-design.css 显式声明 tokens/primitives/components 三层，且 desktop styles 目录仅此一份令牌源', () => {
      const t = css()
      expect(t).toMatch(/唯一令牌源/)
      for (const layer of ['tokens', 'primitives', 'components']) {
        expect(t, `缺层级声明 ${layer}`).toContain(layer)
      }
      expect(readdirSync(resolve(APP, 'styles'))).toEqual(['o2-design.css'])
    })

    it('o2-* 设计类引用不回退（≥ 555 处，路线图基线）', () => {
      const hits = vueSources().match(/o2-/g) ?? []
      expect(hits.length).toBeGreaterThanOrEqual(555)
    })

    it('Tailwind Vite 插件保留：@import "tailwindcss" + @theme 仍可编译', () => {
      expect(vite()).toContain("import tailwindcss from '@tailwindcss/vite'")
      expect(vite()).toMatch(/plugins:\s*\[[^\]]*tailwindcss\(\)/)
      expect(desktopPkg()).toContain('"tailwindcss"')
    })
  })

  describe('② 空 Provider / 空转配置删除', () => {
    it('main.ts 不再 import naive-ui、不再包裹 NConfigProvider', () => {
      const m = main()
      expect(m).not.toContain('naive-ui')
      expect(m).not.toContain('NConfigProvider')
    })

    it('main.ts 直接渲染 RouterView，挂载点不变（渲染不回退）', () => {
      const m = main()
      expect(m).toContain("import { createRouter, createWebHistory, RouterView } from 'vue-router'")
      expect(m).toContain('createApp({ render: () => h(RouterView) })')
      expect(m).toContain("app.mount('#o2-app-root')")
      expect(m).not.toContain('n-config-provider')
    })

    it('vite.config.ts 移除 UnoCSS 空转插件（桌面端无 uno.config / i-* 工具类）', () => {
      const v = vite()
      expect(v).not.toContain('@unocss/vite')
      expect(v).not.toMatch(/UnoCSS\s*\(/)
      expect(v).toContain("import vue from '@vitejs/plugin-vue'")
      expect(v).toMatch(/plugins:\s*\[\s*vue\(\)/)
    })

    it('vite.config.ts 不再保留 naive 分包/预打包空转配置', () => {
      const v = vite()
      expect(v).not.toMatch(/naive\s*:/)
      expect(v).not.toContain('naive-ui')
    })

    it('反证：把 NConfigProvider 包裹塞回 main.ts，渲染断言必失守', () => {
      const mutated = main().replace(
        'createApp({ render: () => h(RouterView) })',
        "createApp({ render: () => h(NConfigProvider, null, { default: () => h(RouterView) }) })",
      )
      expect(mutated).toContain('NConfigProvider')
      expect(mutated).not.toContain('createApp({ render: () => h(RouterView) })')
    })
  })
})
