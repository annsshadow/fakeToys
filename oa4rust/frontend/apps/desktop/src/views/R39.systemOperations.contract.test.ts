// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const V = resolve(import.meta.dirname, './SystemOperationsView.vue')
const M = resolve(import.meta.dirname, '../main.ts')
const F = resolve(import.meta.dirname, '../../../../packages/apis/src/domainFacades.ts')
const src = readFileSync(V, 'utf8')
const main = readFileSync(M, 'utf8')
const facade = readFileSync(F, 'utf8')

const A_OPEN = '<section class="glass-card soa-status" role="region" aria-label="运行状态">'
const B_OPEN = '<section class="glass-card soa-apps" role="region" aria-label="应用与部署">'
const C_OPEN = '<section class="glass-card soa-logs" role="region" aria-label="日志与通知摘要">'
function between(start: string, end: string): string {
  const a = src.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = src.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return src.slice(a, b + end.length)
}

describe('R39 系统运行概览 三分区 IA 契约', () => {
  it('①main.ts /app/admin/operations 真 component 非 redirect，其余路由零改', () => {
    const i = main.indexOf("path: '/app/admin/operations'")
    expect(i).toBeGreaterThanOrEqual(0)
    const block = main.slice(i, main.indexOf('        },', i))
    expect(block).toContain("name: 'SystemOperationsView'")
    expect(block).toContain("component: () => import('./views/SystemOperationsView.vue')")
    expect(block).toContain("title: '运行概览'")
    expect(block).not.toContain('redirect:')
    const aliases = [...main.matchAll(/\{ path: '([^']+)', redirect: '\/app\/admin\/([^']+)' \}/g)]
    expect(aliases.length, '58 条 admin 别名一字不动').toBe(58)
    expect(main).toContain("{ path: '/:pathMatch(.*)*', redirect: '/login' }")
    expect(main).toContain("{ path: '', redirect: '/app/admin/control-panel' }")
    expect(main).toContain("path: 'control-panel'")
    expect(main).toContain("name: 'StudioHub'")
    // R3-A：旧 URL 保留一层 redirect 到日志单入口（旧书签名仍可达）
    expect(main).toContain("redirect: '/app/admin/log-viewer'")
  })

  it('②三分区 role=region 顶层 openings 严格相邻 b=a+1/c=b+1', () => {
    expect(src.match(/role="region"/g)?.length ?? 0).toBe(3)
    // 捕获全部 4 空格顶层开标签（含 div/header），spacer div 插空必须破坏相邻
    const openings = src.split('\n').filter((l) => /^ {4}<(section|div|header)\b/.test(l))
    const a = openings.findIndex((l) => l.includes('aria-label="运行状态"'))
    const b = openings.findIndex((l) => l.includes('aria-label="应用与部署"'))
    const c = openings.findIndex((l) => l.includes('aria-label="日志与通知摘要"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBe(a + 1)
    expect(c).toBe(b + 1)
    expect(between(A_OPEN, B_OPEN)).toContain('运行状态')
    expect(between(B_OPEN, C_OPEN)).toContain('应用与部署')
  })

  it('③运行状态四态链 loading→error→empty→normal 严格相邻', () => {
    const statusSlice = between(A_OPEN, B_OPEN)
    const opens = statusSlice.split('\n').filter((l) => /^ {6}<(p|div|ul)\b/.test(l))
    const i = opens.findIndex((l) => l.includes('appsQuery.isLoading.value'))
    expect(i, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'error 未紧随 loading').toContain('appsLoadError')
    expect(opens[i + 2], 'empty 未紧随 error').toContain('applications.length === 0')
    expect(opens[i + 3], 'normal 未紧随 empty').toContain('soa-list')
  })

  it('④字段按名显式取值，禁位置拆分；门面端点真注册，视图不写死端点', () => {
    const apps = between(B_OPEN, C_OPEN)
    const logs = between(C_OPEN, '</section>')
    expect(apps).toContain('app.name')
    expect(apps).toContain('app.createTime')
    expect(apps).toContain('创建时间')
    expect(apps).not.toContain('deployTime')
    expect(logs).toContain('log.operation_type')
    expect(logs).toContain('log.create_time')
    for (const bad of ['.split(', '.parts[', '[0]', '[1]']) {
      expect(src).not.toContain(bad)
    }
    expect(facade).toContain('systemAdminService')
    expect(facade).toContain("api.get('/api/program_center/application/list')")
    expect(facade).toContain("api.get('/api/log/list')")
    expect(facade).toContain('Object.assign(apis, {')
    expect(src).not.toContain('api.get(')
    expect(src).not.toContain('api.post(')
  })

  it('⑤诚实占位与真链接，无死控件', () => {
    expect(src).toContain('—')
    expect(src).toContain('数据源')
    expect(src).toContain('role="alert"')
    expect(src).toContain('role="status"')
    expect(src).toContain('@click="reloadApps"')
    expect(src).toContain('to="/app/admin/program"')
    expect(src).toContain('to="/app/admin/log-viewer"')
    expect(src).toContain('data-testid="system-operations-view"')
  })
})
