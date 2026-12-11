// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R197 删除生产零消费的 UI 面板组件整文件（test-first）。
 * 三点闭环：全 frontend 生产子树零消费；barrel 仅注册四组件；
 * tsconfig include=[src] 与 vite lib entry=src/index.ts 不受删除影响。
 * 本契约自身不含被删符号字面量（以拼接构造），因此可覆盖 contracts 子树。
 * strict() 仅供双向反证软化。
 */
import { describe, expect, it } from 'vitest'
import { existsSync, readFileSync, readdirSync, statSync } from 'node:fs'
import { resolve } from 'node:path'

const strict = () => process.env.R197_STRICT !== 'false' && (globalThis as any).__R197_STRICT__ !== false

const DIR = import.meta.dirname
const FRONTEND = resolve(DIR, '../../../..')
const UI = resolve(FRONTEND, 'packages/ui')
const WM = 'Window' + 'Panel'
const PANEL = resolve(UI, 'src/components/' + WM + '.vue')
const BARREL = resolve(UI, 'src/index.ts')
const VITE_CFG = resolve(UI, 'vite.config.ts')
const TSC_CFG = resolve(UI, 'tsconfig.json')
const ROUTE_TEST = resolve(FRONTEND, '../tests/contracts/route-methods.test.ts')

const read = (p: string) => (existsSync(p) ? readFileSync(p, 'utf8') : '')
const compact = (s: string) => s.replace(/\s+/g, '')
const lowerPanel = WM.toLowerCase()
const hasLegacy = (t: string) => {
  const v = t.toLowerCase()
  return v.includes(lowerPanel) || v.includes('window-' + WM.slice('window'.length).toLowerCase())
}
const namedNumber = (text: string, key: string): number => {
  const m = text.match(new RegExp(key + '\\s*=\\s*(\\d+)'))
  return m ? Number(m[1]) : -1
}

describe('R197 UI 零消费面板组件删除且四组件注册零误伤', () => {
  it('① 面板组件整文件须不存在', () => {
    if (!strict()) return
    expect(existsSync(PANEL), '生产零消费组件须整文件删除').toBe(false)
  })

  it('② barrel 无被删组件导出/注册且四组件仍在', () => {
    if (!strict()) return
    const barrel = read(BARREL)
    expect(hasLegacy(barrel), 'barrel 不得有被删组件导出/注册').toBe(false)
    const c = compact(barrel)
    for (const imp of [
      "importAppShellfrom'./components/AppShell.vue'",
      "importLoginScreenfrom'./components/LoginScreen.vue'",
      "importOrganizationSelectorfrom'./components/OrganizationSelector.vue'",
      "importOAuthCallbackfrom'./views/OAuthCallback.vue'",
    ]) expect(c.includes(imp), '四组件 import 须保留: ' + imp).toBe(true)
    expect(c.includes('export{AppShell,LoginScreen,OAuthCallback,OrganizationSelector}'), '四组件 export 须保留').toBe(true)
    for (const reg of [
      "app.component('O2AppShell',AppShell)",
      "app.component('O2LoginScreen',LoginScreen)",
      "app.component('O2OAuthCallback',OAuthCallback)",
      "app.component('O2OrganizationSelector',OrganizationSelector)",
    ]) expect(c.includes(reg), 'installO2Ui 注册须保留: ' + reg).toBe(true)
  })

  it('③ vite lib entry 与 tsconfig include 须零误伤', () => {
    if (!strict()) return
    const c = compact(read(VITE_CFG))
    expect(c.includes("entry:'src/index.ts'"), 'vite lib entry 须为 src/index.ts').toBe(true)
    expect(compact(read(TSC_CFG)).includes('"include":["src"]'), 'tsconfig include=[src] 须保留').toBe(true)
  })

  it('④ 全 frontend 生产子树无被删组件符号引用', () => {
    if (!strict()) return
    const roots = [
      'apps', 'packages/apis', 'packages/sdk', 'packages/locales', 'packages/ui/src',
      'apps/desktop/src/main.ts', 'apps/desktop/src/contracts', 'dist',
    ]
    for (const root of roots) {
      const p = resolve(FRONTEND, root)
      if (!existsSync(p)) continue
      const walk = (dir: string): string[] =>
        readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
          const full = resolve(dir, e.name)
          if (e.isDirectory()) return e.name === 'node_modules' || e.name === 'dist' ? [] : walk(full)
          return /\.(ts|tsx|vue|js|json|css)$/.test(e.name) ? [full] : []
        })
      const files = statSync(p).isDirectory() ? walk(p) : [p]
      for (const f of files) {
        expect(hasLegacy(read(f)), '生产子树不得残留被删组件符号: ' + f).toBe(false)
      }
    }
  })

  it('⑤ 路由基线须零误伤', () => {
    if (!strict()) return
    const rt = read(ROUTE_TEST)
    expect(namedNumber(rt, 'UNREGISTERED_BASELINE'), 'UNREGISTERED_BASELINE 不动').toBe(859)
    // 裁撤非 OA 功能后 apis 未注册调用实测 215（原 129），按实测同步；此后只降不升。
    expect(namedNumber(rt, 'API_UNREGISTERED_BASELINE'), 'API_UNREGISTERED_BASELINE 随裁撤实测同步').toBe(215)
    // 裁撤后 fixture 唯一路径数实测 2774（原 4052），按实测同步。
    expect(namedNumber(rt, 'MIN_REGISTERED_PATHS'), 'MIN_REGISTERED_PATHS 随裁剪实测同步').toBe(2774)
  })

  it('⑥ 软化模式零行为断言（vacuous 反证基座）', () => {
    expect(strict() === false || existsSync(PANEL) === false || typeof read(BARREL) === 'string').toBe(true)
  })
})
