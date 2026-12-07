// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const shell = readFileSync(resolve(import.meta.dirname, 'AppShell.vue'), 'utf8')
const mainTs = readFileSync(resolve(import.meta.dirname, '../../../../apps/desktop/src/main.ts'), 'utf8')
const domainSource = readFileSync(resolve(import.meta.dirname, 'pcPrimaryNav.ts'), 'utf8')

const domainBlock = domainSource.slice(
  domainSource.indexOf('export const PC_DOMAINS'),
  domainSource.indexOf('export const TARGET_IA_ROUTES'),
)
const domainLabels = [...domainBlock.matchAll(/'([^']+)'/g)].map((m) => m[1])

const registeredPaths = new Set<string>()
for (const m of mainTs.matchAll(/path: '([^']+)'/g)) {
  const p = m[1]
  if (p.startsWith('/') || p === '') registeredPaths.add(p)
  else if (!p.includes(':')) registeredPaths.add('/' + p)
}

const navPaths = [...new Set([...shell.matchAll(/path: '(\/[^']+)'/g)].map((m) => m[1]))]

describe('AppShell 唯一权威六域 IA 与路由完整性', () => {
  it('侧栏真实渲染 pcPrimaryNav.ts 六域，顺序由单一数据源决定', () => {
    expect(domainLabels).toEqual(['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理', '日志与审计'])
    expect(shell).toContain('v-for="group in pcPrimaryNavGroups"')
    expect(shell).toContain("from './pcPrimaryNav'")
    expect(shell).toContain('aria-label="主导航"')
    expect(shell).toContain(":aria-current=\"isActive(item.path) ? 'page' : undefined\"")
    expect(shell).toContain('@keydown.enter="navigate(item)"')
    for (const label of domainLabels) expect(domainSource).toContain(`'${label}'`)
  })

  it('旧版视图、设计器中心与双导航模型已彻底删除，无新旧两套并存', () => {
    for (const token of ['studioVisible', 'studioNav', 'legacyNavItems', 'legacyAdminItems', 'LEGACY_ADMIN_PATHS', 'navGroups', 'adminGroup', 'adminNavGroups', '（旧版）', '旧版入口', '业务页直达']) {
      expect(shell, token).not.toContain(token)
    }
    expect(domainLabels).not.toContain('设计器中心')
    expect(domainSource).not.toContain('STUDIO_SUBPAGES')
    expect(mainTs).not.toContain('AdminLayout')
  })

  it('全部导航项都在 main.ts 注册，无死链', () => {
    const missing = navPaths.filter((p) => !registeredPaths.has(p))
    expect(missing, `无对应注册路由的导航项: ${missing.join(', ')}`).toEqual([])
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
    expect(start, '未找到移动端导航定义').toBeGreaterThan(-1)
    const end = shell.indexOf('function isActive', start)
    const mobile = shell.slice(start, end > -1 ? end : undefined)
    const mobilePaths = [...mobile.matchAll(/path: '(\/[^']+)'/g)].map((m) => m[1])
    expect(mobilePaths).toEqual(['/workbench/today', '/approval/todo', '/content/files', '/personal'])
    for (const p of mobilePaths) expect(registeredPaths.has(p), `${p} 未注册`).toBe(true)
  })
})
