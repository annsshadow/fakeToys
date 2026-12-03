// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R298/R103 管理区契约：分组侧栏是 main.ts 嵌套路由的安全子集。
 * R103 起 6 个零硬编码 o2oa 遗留设计器页面仅从侧栏移除（IA 瘦身），
 * 路由与 R297 别名保留（旧 URL 不落 /login、29 份保护契约不回归）。
 * 1) adminNav.ts 恰好六组，条目按定稿归类；
 * 2) 侧栏 52 项 ⊆ main.ts AdminLayout children 58 条路由，标签与 meta.title 同源；
 * 3) 6 个被砍页面仍在 main.ts 路由/别名中可达，但不在侧栏；
 * 4) main.ts 嵌套结构：import AdminLayout + path 'admin' + '' redirect 控制面板；
 * 5) 58 条 R297 旧路径 redirect 别名与 admin 角色守卫逐字保留。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { adminNavGroups } from './adminNav'

const mainTs = readFileSync(resolve(import.meta.dirname, '../../main.ts'), 'utf8')

function adminChildrenBlock(): string {
  const start = mainTs.indexOf("path: 'admin',")
  expect(start, 'main.ts 必须有嵌套管理区父路由 path: admin').toBeGreaterThan(-1)
  const end = mainTs.indexOf('\n      ],', start)
  expect(end, '管理区 children 数组必须闭合').toBeGreaterThan(start)
  return mainTs.slice(start, end)
}

const EXPECTED_GROUPS: Record<string, string[]> = {
  组织与权限: ['role', 'three-member', 'appinfo'],
  内容管理: [
    'document', 'category', 'hotpic', 'template', 'collect', 'form', 'view', 'fileinfo',
    'cms-column', 'cms-column-manager', 'cms-index', 'cms-dict-designer',
    'cms-form-designer', 'cms-view-designer', 'cms-script-designer', 'cms-xform',
  ],
  流程管理: [
    'process-designer', 'form-designer', 'process-task-center', 'process-manager',
    'process-form-designer', 'process-dict-designer', 'process-xform', 'process-application',
  ],
  查询中心: [
    'query', 'queryview', 'query-query', 'query-explorer', 'query-manager-deep',
    'query-designer', 'query-statement-designer', 'query-table-designer',
    'query-view-designer', 'query-stat-designer',
  ],
  门户管理: ['portal', 'portal-designer', 'portal-dict-designer', 'portal-page-designer', 'portal-widget-designer'],
  系统运维: [
    'control-panel', 'design-center', 'program', 'server', 'config-designer',
    'deployment', 'log-viewer', 'jpush', 'pdf-viewer', 'common',
  ],
}

const PRUNED = ['find-designer', 'cms-module', 'query-importer-designer', 'service-invoke-designer', 'process-script-designer', 'portal-script-designer']

describe('R298 管理区分组侧栏与嵌套路由契约', () => {
  it('恰好六组，组名与归类符合定稿', () => {
    expect(adminNavGroups.map((g) => g.label)).toEqual([
      '组织与权限', '内容管理', '流程管理', '查询中心', '门户管理', '系统运维',
    ])
    for (const group of adminNavGroups) {
      expect(group.icon, `${group.label} 组必须有图标`).toBeTruthy()
      expect(
        group.items.map((i) => i.path.replace('/app/admin/', '')).sort(),
        `${group.label} 组成员必须符合定稿归类`,
      ).toEqual([...EXPECTED_GROUPS[group.label]].sort())
    }
  })

  it('每个条目都有 /app/admin/ 前缀、中文标签与图标，且无重复', () => {
    const items = adminNavGroups.flatMap((g) => g.items)
    const paths = items.map((i) => i.path)
    expect(new Set(paths).size, '分组条目不得重复').toBe(paths.length)
    for (const item of items) {
      expect(item.path.startsWith('/app/admin/'), item.path).toBe(true)
      expect(item.label, `${item.path} 标签`).toBeTruthy()
      expect(item.icon, `${item.path} 图标`).toBeTruthy()
    }
  })

  it('侧栏52项是main.ts嵌套children的单向安全子集，标签与meta.title同源', () => {
    const block = adminChildrenBlock()
    const routes = [
      ...block.matchAll(
        /\{\s*path: '([^']+)',\s*name: '[^']+',\s*component: \(\) => import\('\.\/views\/[^']+'\),\s*meta: \{ title: '([^']+)' \},?\s*\}/g,
      ),
    ].map((m) => ({ path: m[1], title: m[2] }))
    expect(routes.length, '嵌套管理区必须保留全部 58 条路由（R103 不删路由）').toBe(58)
    const navItems = new Map(adminNavGroups.flatMap((g) => g.items).map((i) => [i.path, i.label]))
    expect(navItems.size, '侧栏应为 52 项').toBe(52)
    const routeMap = new Map(routes.map((r) => ['/app/admin/' + r.path, r.title]))
    for (const [path, label] of navItems) {
      expect(routeMap.get(path), `${path} 侧栏标签必须等于 meta.title`).toBe(label)
    }
  })

  it('R103 六页从侧栏移除，但路由与R297别名仍可达（旧URL不落login）', () => {
    const block = adminChildrenBlock()
    const navPaths = adminNavGroups.flatMap((g) => g.items).map((i) => i.path)
    for (const p of PRUNED) {
      expect(navPaths.some((x) => x === '/app/admin/' + p), p + ' 不应出现在侧栏').toBe(false)
      expect(block.includes("path: '" + p + "'"), p + ' 路由必须保留以免旧URL死链').toBe(true)
      expect(mainTs.includes("{ path: '" + p + "', redirect: '/app/admin/" + p + "' }"), p + ' R297别名必须保留').toBe(true)
    }
  })

  it('main.ts 嵌套结构与入口 redirect 正确', () => {
    expect(mainTs).toContain("import AdminLayout from './components/admin/AdminLayout.vue'")
    expect(mainTs).toContain('component: AdminLayout,')
    expect(adminChildrenBlock()).toContain("{ path: '', redirect: '/app/admin/control-panel' }")
    expect(mainTs, '不得残留平铺 admin/* 路由').not.toMatch(/path: 'admin\/[^']+'/)
  })

  it('58 条 R297 旧路径 redirect 别名逐条保留', () => {
    const aliases = [...mainTs.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
    const block = adminChildrenBlock()
    for (const m of aliases) {
      expect(block.includes("{ path: '" + m[2] + "',"), '别名 ' + m[1] + ' 的目标必须已注册').toBe(true)
    }
  })

  it('admin 角色守卫与登录守卫逐字保留', () => {
    expect(mainTs).toContain("if (to.path.startsWith('/app/admin')) {")
    expect(mainTs).toContain('const roles = session.state.user?.roles ?? []')
    expect(mainTs).toContain("const isAdmin = roles.some((role) => role.toLowerCase() === 'admin')")
    expect(mainTs).toContain("if (!isAdmin) return { name: 'Dashboard' }")
    expect(mainTs).toContain("return { name: 'Login', query: { redirect: to.fullPath } }")
  })
})
