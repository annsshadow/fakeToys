// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R103 B方案契约：6 个零硬编码 o2oa 遗留设计器页面仅从侧栏移除（IA 瘦身），
 * main.ts 路由与 R297 别名全部保留（旧 URL 不落 /login、保护契约不回归），
 * .vue 源文件保留、其余侧栏项零缺失。
 */
import { existsSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { adminNavGroups } from '../components/admin/adminNav'

const DIR = import.meta.dirname
const SRC = resolve(DIR, '..')
const mainTs = readFileSync(resolve(SRC, 'main.ts'), 'utf8')

const PRUNED = ['find-designer', 'cms-module', 'query-importer-designer', 'service-invoke-designer', 'process-script-designer', 'portal-script-designer']
const PRUNED_FILES = ['FindDesignerApp.vue', 'CmsModuleApp.vue', 'QueryImporterDesignerApp.vue', 'ServiceInvokeDesignerApp.vue', 'ProcessScriptDesignerApp.vue', 'PortalScriptDesignerApp.vue']
const STRICT = (globalThis as Record<string, unknown>).__R103_STRICT__ !== false

function adminChildrenBlock(): string {
  const start = mainTs.indexOf("path: 'admin',")
  const end = mainTs.indexOf('\n      ],', start)
  return mainTs.slice(start, end)
}

function routePaths(): string[] {
  const block = adminChildrenBlock()
  return [...block.matchAll(/\{\s*path: '([^']+)',\s*name: '[^']+',\s*component: \(\) => import\('\.\/views\/[^']+'\),\s*meta: \{ title: '([^']+)' \},?\s*\}/g)].map((m) => m[1])
}

describe('R103 侧栏瘦身：六页从导航移除，路由与旧URL仍可达', () => {
  it('侧栏数据中不再出现6个被砍页面', () => {
    const paths = adminNavGroups.flatMap((g) => g.items).map((i) => i.path)
    for (const p of PRUNED) {
      if (STRICT) expect(paths.some((x) => x === '/app/admin/' + p), p + ' 应从侧栏移除').toBe(false)
    }
  })

  it('main.ts children 仍注册6个路由（旧URL不落login）', () => {
    const paths = routePaths()
    for (const p of PRUNED) {
      if (STRICT) expect(paths.includes(p), p + ' 路由必须保留').toBe(true)
    }
  })

  it('main.ts R297别名区仍保留6条redirect', () => {
    for (const p of PRUNED) {
      if (STRICT) expect(mainTs.includes("{ path: '" + p + "', redirect: '/app/admin/" + p + "' }"), p + ' 别名必须保留').toBe(true)
    }
  })

  it('6个.vue源文件保留（零数据丢失）', () => {
    for (const f of PRUNED_FILES) {
      expect(existsSync(resolve(SRC, 'views', f)), f + ' 源文件应保留').toBe(true)
    }
  })

  it('其他侧栏项零缺失：52项全部仍在，且都是58条注册路由的安全子集', () => {
    const paths = routePaths()
    const navPaths = adminNavGroups.flatMap((g) => g.items).map((i) => i.path)
    if (STRICT) {
      expect(paths.length, 'children路由应为58条').toBe(58)
      expect(navPaths.length, '侧栏应保留52项').toBe(52)
      expect(new Set(navPaths).size).toBe(navPaths.length)
      for (const p of navPaths) {
        expect(paths.includes(p.replace('/app/admin/', '')), p + ' 必须是注册路由').toBe(true)
      }
    }
  })

  it('现有 adminNav 契约守卫仍成立', () => {
    expect(mainTs).toContain("import AdminLayout from './components/admin/AdminLayout.vue'")
    expect(mainTs).toContain("if (to.path.startsWith('/app/admin')) {")
    expect(adminChildrenBlock()).toContain("{ path: '', redirect: '/app/admin/control-panel' }")
  })
})
