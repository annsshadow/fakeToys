// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { PC_DOMAINS, TARGET_IA_ROUTES, pcPrimaryNavGroups } from '@oa4rust/ui/components/pcPrimaryNav'

const mainTs = readFileSync(resolve(import.meta.dirname, './main.ts'), 'utf8')

// 装配配置源码断言的容忍空白/引号正则：main.ts 是路由装配入口（import 即启动 app、
// routes 内联未 export、无组件可挂载），第三范式 createApp 挂载不适用；这类"配置
// 是否登记"的断言只能查装配源码文本，但 needle 不能绑死单引号/空格排版。
// \s* 容忍任意空白，['"] 容忍单双引号，路由串按正则转义防 `:id`/`.` 被当元字符。
const asRe = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
const routeLiteral = (p: string) => new RegExp(`['"]\\s*${asRe(p)}\\s*['"]`)

describe('PC IA 六域唯一权威导航与路由契约', () => {
  it('TF-NAV-1 一级导航恰好六域且顺序固定', () => {
    expect([...PC_DOMAINS]).toEqual(['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理', '日志与审计'])
    expect(pcPrimaryNavGroups.map((g) => g.label)).toEqual([...PC_DOMAINS])
  })

  it('TF-NAV-2 默认视图无 designer/技术模块命名', () => {
    const text = JSON.stringify(pcPrimaryNavGroups)
    expect(text).not.toMatch(/designer|query-|cms-|portal-/)
  })

  it('TF-NAV-3 设计器中心与全部旧版入口已彻底裁撤，无新旧两套并存', () => {
    expect(pcPrimaryNavGroups.some((g) => g.label === '设计器中心')).toBe(false)
    expect(JSON.stringify(pcPrimaryNavGroups)).not.toContain('旧版')
    for (const token of ['/studio', 'BBSForum', 'IMChat', 'MeetingApp', 'FormDesigner', 'ProcessDesigner', 'QueryStatementDesigner', 'legacyNavItems', 'adminNavGroups', 'pcDomains']) {
      expect(mainTs, token).not.toContain(token)
    }
  })

  it('TF-NAV-4 菜单层级不超过两级，详情 drill-down 页不进菜单', () => {
    for (const g of pcPrimaryNavGroups) {
      expect(Object.keys(g)).not.toContain('children')
      for (const item of g.items) expect(item.path).not.toContain(':id')
    }
    const menuPaths = pcPrimaryNavGroups.flatMap((g) => g.items.map((i) => i.path))
    for (const p of ['/approval/detail/:id', '/org/person/:id', '/content/detail/:id']) {
      expect(menuPaths, p).not.toContain(p)
    }
  })

  it('TF-ROUTE-1 目标 IA 路由全集已注册', () => {
    for (const p of TARGET_IA_ROUTES) {
      expect(mainTs, p).toMatch(routeLiteral(p))
    }
  })

  it('URL-ALIAS-1 旧 58 条 redirect 别名已作废，仅保留 AppShellHome 与 login 兜底', () => {
    const aliases = [...mainTs.matchAll(/\{\s*path\s*:\s*['"][^'"]*['"]\s*,\s*redirect\s*:\s*['"]\/admin\/[^'"]+['"]\s*\}/g)]
    expect(aliases.length).toBe(0)
    const redirects = [...mainTs.matchAll(/redirect\s*:\s*['"]([^'"]+)['"]/g)].map((m) => m[1])
    expect(redirects.sort()).toEqual(['/login', '/workbench/today'])
  })

  it('URL-FALLBACK-1 未知路径兜底 /login 保留', () => {
    expect(mainTs).toMatch(
      /\{\s*path\s*:\s*['"]\/:pathMatch\(\.\*\)\*\/?['"]\s*,\s*redirect\s*:\s*['"]\/login['"]\s*\}/,
    )
  })
})
