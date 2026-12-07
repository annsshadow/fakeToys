// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

/**
 * R2/R3 PC IA 侧栏契约：从旧 4+1 展示结构演进为六域任务导航。
 * 保护性意图不变：无死链、58 条管理路由可达、a11y 不回退；断言只增不减。
 */
const shell = readFileSync(resolve(import.meta.dirname, 'AppShell.vue'), 'utf8')
const mainTs = readFileSync(resolve(import.meta.dirname, '../../../../apps/desktop/src/main.ts'), 'utf8')
const domainSource = readFileSync(resolve(import.meta.dirname, 'pcPrimaryNav.ts'), 'utf8')

const navPaths = [...new Set([...shell.matchAll(/path: '(\/app\/[^']+)'/g)].map((m) => m[1]))]
const pcDomainsBlock = domainSource.slice(
  domainSource.indexOf('export const PC_DOMAINS'),
  domainSource.indexOf('export const STUDIO_SUBPAGES'),
)
const studioBlock = domainSource.slice(
  domainSource.indexOf('export const STUDIO_SUBPAGES'),
  domainSource.indexOf('/** 目标 IA 路由全集'),
)
const domainLabels = [...pcDomainsBlock.matchAll(/'([^']+)'/g)].map((m) => m[1])
const studioSubpages = [...studioBlock.matchAll(/'([^']+)'/g)].map((m) => m[1])

const adminBlockStart = mainTs.indexOf("path: 'admin',")
const adminBlockEnd = mainTs.indexOf('\n      ],', adminBlockStart)
const adminBlock = adminBlockStart > -1 ? mainTs.slice(adminBlockStart, adminBlockEnd) : ''
const adminComponentPaths = new Set(
  [...adminBlock.matchAll(/\{\s*path: '([^']+)',\s*name: '[^']+'/g)].map((m) => `/app/admin/${m[1]}`),
)

const registeredPaths = new Set<string>()
for (const m of mainTs.matchAll(/path: '([^']+)'/g)) {
  const p = m[1]
  if (p.startsWith('/app/') || p === '/app') registeredPaths.add(p)
  else if (!p.startsWith('/') && p !== '' && !p.includes(':')) registeredPaths.add(`/app/${p}`)
}
for (const p of adminComponentPaths) registeredPaths.add(p)

describe('AppShell 六域 IA 与路由完整性（R2 / R3）', () => {
  it('侧栏真实渲染六域，顺序由 UI 内单一数据源决定', () => {
    expect(domainLabels).toEqual(['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理', '日志与审计'])
    expect(shell).toContain('v-for="group in pcPrimaryNavGroups"')
    expect(shell).toContain("from './pcPrimaryNav'")
    expect(shell).not.toContain('apps/desktop')
    expect(shell).toContain('aria-label="主导航"')
    expect(shell).toContain(":aria-current=\"isActive(item.path) ? 'page' : undefined\"")
    expect(shell).toContain('@keydown.enter="navigate(item)"')
    for (const label of domainLabels) expect(domainSource).toContain(`'${label}'`)
  })

  it('设计器中心受控独立，六子页不并入一级六域', () => {
    expect(shell).toContain('v-if="studioVisible"')
    expect(shell).toContain('studioNav.children')
    expect(shell).toContain('role.toLowerCase()')
    expect(domainLabels).not.toContain('设计器中心')
    expect(studioSubpages.sort()).toEqual(['config', 'content', 'form', 'portal', 'process', 'query'])
  })

  it('移除 disabled 的「工具」占位项', () => {
    expect(shell).not.toMatch(/label: '工具'/)
    expect(shell).not.toMatch(/disabled: true/)
  })

  it('全部导航项都在 main.ts 注册（含 /app/admin/*，无死链）', () => {
    const missing = navPaths.filter((p) => !registeredPaths.has(p))
    expect(missing, `无对应注册路由的导航项: ${missing.join(', ')}`).toEqual([])
  })

  it('R2：58 条旧管理路由仍全部注册且经命令面板可达，旧 URL 无死链', () => {
    expect(shell).toContain('LEGACY_ADMIN_PATHS')
    expect(shell).toContain('...legacyAdminItems')
    expect(shell).toContain('...legacyAdminItems,')
    const legacyBlock = shell.slice(shell.indexOf('const LEGACY_ADMIN_PATHS'), shell.indexOf('const studioVisible'))
    const legacyPaths = [...new Set([...legacyBlock.matchAll(/^  '([a-z][a-z-]*)',$/gm)].map((m) => m[1]))]
    expect(legacyPaths.length, '旧管理路由锚点必须保留 58 条').toBe(58)
    const missingComponents = legacyPaths.filter((p) => !adminComponentPaths.has(`/app/admin/${p}`))
    expect(missingComponents, `未注册的管理路由锚点: ${missingComponents.join(', ')}`).toEqual([])
    const missingCommands = [...adminComponentPaths].filter((p) => !legacyPaths.includes(p.slice('/app/admin/'.length)))
    expect(missingCommands, `命令面板未覆盖旧管理路由: ${missingCommands.join(', ')}`).toEqual([])
    expect(adminComponentPaths.size, '嵌套管理路由必须保留全部 58 条').toBe(58)
    expect(mainTs).toContain('component: AdminLayout,')
  })

  it('命令面板 a11y 与焦点陷阱保持不回退', () => {
    expect(shell).toContain('role="dialog"')
    expect(shell).toContain('aria-modal="true"')
    expect(shell).toContain('installFocusTrap(')
    expect(shell).toContain('role="listbox"')
    expect(shell).toContain('role="option"')
  })

  it('移动端仅保留业务页且均为已注册路由', () => {
    const start = shell.indexOf('const mobileNavItems')
    const end = shell.indexOf('function isActive', start)
    expect(start, '未找到移动端导航定义').toBeGreaterThan(-1)
    const mobile = shell.slice(start, end)
    const mobilePaths = [...mobile.matchAll(/path: '(\/app\/[^']+)'/g)].map((m) => m[1])
    expect(mobilePaths).toEqual(['/app/dashboard', '/app/process', '/app/im', '/app/personal'])
    for (const p of mobilePaths) expect(registeredPaths.has(p), `${p} 未注册`).toBe(true)
  })
})
