// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import {
  PC_DOMAINS,
  pcPrimaryNavGroups,
  studioNav,
  STUDIO_SUBPAGES,
  TARGET_IA_ROUTES,
} from './ia/pcDomains'

const mainTs = readFileSync(resolve(import.meta.dirname, './main.ts'), 'utf8')

describe('PC IA 六域导航与路由契约（R3 / f3 / f5）', () => {
  it('TF-NAV-1 一级导航恰好六域且顺序固定', () => {
    expect(PC_DOMAINS).toEqual(['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理', '日志与审计'])
    expect(pcPrimaryNavGroups.map((g) => g.label)).toEqual(PC_DOMAINS)
  })

  it('TF-NAV-2 默认视图无 designer/技术模块命名', () => {
    const text = JSON.stringify(pcPrimaryNavGroups)
    expect(text).not.toMatch(/designer|query-|cms-|portal-/)
  })

  it('TF-NAV-3 设计器中心为受控独立入口，六子页注册且不并入六域', () => {
    expect(studioNav.label).toBe('设计器中心')
    expect(studioNav.children.map((s) => s.key)).toEqual([...STUDIO_SUBPAGES])
    expect(pcPrimaryNavGroups.some((g) => g.label === '设计器中心')).toBe(false)
    for (const sub of STUDIO_SUBPAGES) expect(mainTs, sub).toContain('/app/studio/' + sub)
  })

  it('TF-NAV-4 菜单层级不超过两级，详情 drill-down 页不进菜单', () => {
    for (const g of pcPrimaryNavGroups) {
      expect(Object.keys(g)).not.toContain('children')
      for (const item of g.items) expect(item.path).not.toContain(':id')
    }
    const menuPaths = pcPrimaryNavGroups.flatMap((g) => g.items.map((i) => i.path))
    for (const p of ['/app/approval/detail/:id', '/app/org/person/:id', '/app/content/detail/:id']) {
      expect(menuPaths, p).not.toContain(p)
    }
  })

  it('TF-ROUTE-1 目标 IA 路由全集已注册', () => {
    for (const p of TARGET_IA_ROUTES) expect(mainTs, p).toContain(p)
  })

  it('URL-ALIAS-1 旧 58 条 redirect 别名保留（保护性锁）', () => {
    const aliases = [...mainTs.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length).toBe(58)
    for (const m of aliases) expect(m[1]).toBe(m[2])
  })

  it('URL-FALLBACK-1 未知路径兜底 /login 保留（保护性锁）', () => {
    expect(mainTs).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
  })
})
