// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R515 桌面收藏页契约：门面三端点逐字、错误口径复用、路由与导航登记。
 *
 * 三条独立反证都从真实源文件文本做一次性变异，先证明变异确实发生，再证明
 * 对应守卫会失守：
 *  ⑤ list 路径改成 /program/collect/list/all → 端点守卫必红；
 *  ⑥ 删掉内容中心组「我的收藏」导航项 → 导航守卫必红；
 *  ⑦ 删掉 main.ts 的 /content/collect 路由块 → 路由守卫必红。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
// views → src → desktop → apps → frontend
const frontendRoot = path.resolve(here, '../../../..')
const facadeSrc = readFileSync(path.join(frontendRoot, 'packages/apis/src/domainFacades.ts'), 'utf8')
const viewSrc = readFileSync(path.join(here, 'CollectView.vue'), 'utf8')
const errorSrc = readFileSync(path.join(here, 'collectError.ts'), 'utf8')
const mainSrc = readFileSync(path.join(here, '../main.ts'), 'utf8')
const navSrc = readFileSync(path.join(frontendRoot, 'packages/ui/src/components/pcPrimaryNav.ts'), 'utf8')
const shellSrc = readFileSync(path.join(frontendRoot, 'packages/ui/src/components/AppShell.vue'), 'utf8')

/** 门面 collectService 块里的「方法 路径」清单（路径保留 ${...} 原文）。 */
function collectEndpoints(src: string): string[] {
  const start = src.indexOf('export const collectService')
  const end = src.indexOf('export const recycleService', start)
  if (start < 0 || end < 0) return []
  const out: string[] = []
  for (const line of src.slice(start, end).split('\n')) {
    const method = /api\.(get|post|delete)\(/.exec(line)?.[1]
    if (!method) continue
    const open = line.indexOf('(', line.indexOf(method))
    out.push(method + ' ' + line.slice(open + 1).split(/["'\x60]/)[1])
  }
  return out
}

/** main.ts 里 /content/collect 的路由块。 */
function routeBlock(src: string): string {
  const start = src.indexOf("path: '/content/collect'")
  if (start < 0) return ''
  const open = src.lastIndexOf('{', start)
  const close = src.indexOf('\n        },', start)
  return close < 0 ? '' : src.slice(open, close)
}

/** 内容中心组里的「我的收藏」导航项所在行。 */
function navItem(src: string): string {
  return src.split('\n').find((l) => l.includes("path: '/content/collect'") && l.includes("label: '我的收藏'")) ?? ''
}

describe('R515 桌面收藏页（/content/collect）', () => {
  it('① 门面只新增 list/create/remove 三方法，路径与 HTTP 方法与后端注册逐字一致', () => {
    expect(collectEndpoints(facadeSrc)).toEqual([
      'get /program/collect/list',
      'post /program/collect',
      'delete /program/collect/delete/' + '${encodeURIComponent(id)}',
    ])
    const assignBlock = facadeSrc.slice(facadeSrc.indexOf('Object.assign(apis'))
    // t384 删除了 systemAdminService（t395 复核确认 0 调用）；不再期待它出现在聚合里。
    for (const key of ['workbench', 'approval', 'org', 'content', 'processStart', 'columnAdmin', 'fileAdmin']) {
      expect(assignBlock, key).toContain(key + ': ')
    }
    expect(assignBlock, 'systemAdmin').not.toContain('systemAdmin: systemAdminService')
    expect(assignBlock).toContain('collect: collectService,')
  })

  it('② 错误口径复用 collectError.ts（PermissionError 区分 403），视图不复制第二份文案', () => {
    expect(viewSrc).toContain("import { collectMutationErrorMessage } from './collectError'")
    expect(viewSrc).toContain('collectMutationErrorMessage(')
    expect(errorSrc).toContain('export function collectMutationErrorMessage')
    expect(errorSrc).toContain('PermissionError')
    expect(errorSrc).toContain("COLLECT_FORBIDDEN_MESSAGE = '没有权限操作这条收藏'")
    expect(viewSrc).not.toContain('没有权限操作这条收藏')
    expect(viewSrc).not.toContain('操作失败，请重试')
  })

  it('③ main.ts 在内容中心段注册 /content/collect → CollectView', () => {
    const block = routeBlock(mainSrc)
    expect(block).toContain("path: '/content/collect'")
    expect(block).toContain("component: () => import('./views/CollectView.vue')")
    expect(block).toContain("meta: { title: '内容中心 · 我的收藏' }")
  })

  it('④ 导航与 TARGET_IA_ROUTES 同时登记 /content/collect，六域顺序与移动端四项未变', () => {
    expect(navItem(navSrc)).not.toBe('')
    expect(navSrc).toContain("'/content/collect',")
    const contentGroup = navSrc.slice(navSrc.indexOf("label: '内容中心'"), navSrc.indexOf("label: '系统管理'"))
    expect(contentGroup.indexOf("'/content/search'")).toBeLessThan(contentGroup.indexOf("'/content/collect'"))
    expect(contentGroup.indexOf("'/content/collect'")).toBeLessThan(contentGroup.indexOf("'/content/recycle'"))
    const domains = navSrc
      .slice(navSrc.indexOf('export const PC_DOMAINS'), navSrc.indexOf('export const TARGET_IA_ROUTES'))
      .match(/'[^']+'/g)?.map((s) => s.slice(1, -1)) ?? []
    expect(domains).toEqual(['我的工作台', '审批与任务', '组织与人员', '内容中心', '系统管理', '日志与审计'])
    const mobileStart = shellSrc.indexOf('const mobileNavItems')
    const mobileBlock = shellSrc.slice(mobileStart, shellSrc.indexOf('\n]', mobileStart) + 2)
    for (const p of ['/workbench/today', '/approval/todo', '/content/files', '/personal']) {
      expect(mobileBlock).toContain("path: '" + p + "'")
    }
  })

  it('⑤ 反证一：list 路径改成 /program/collect/list/all → 端点守卫必红', () => {
    expect(collectEndpoints(facadeSrc)).toContain('get /program/collect/list')
    const mutated = facadeSrc.replace("api.get('/program/collect/list')", "api.get('/program/collect/list/all')")
    expect(mutated).not.toBe(facadeSrc)
    expect(collectEndpoints(mutated)).not.toContain('get /program/collect/list')
    expect(collectEndpoints(mutated)).toContain('get /program/collect/list/all')
  })

  it('⑥ 反证二：删掉「我的收藏」导航项 → 导航守卫必红', () => {
    expect(navItem(navSrc)).not.toBe('')
    const mutated = navSrc.split('\n').filter((l) => !(l.includes("path: '/content/collect'") && l.includes("label: '我的收藏'"))).join('\n')
    expect(mutated).not.toBe(navSrc)
    expect(navItem(mutated)).toBe('')
  })

  it('⑦ 反证三：删掉 main.ts 的 /content/collect 路由块 → 路由守卫必红', () => {
    const block = routeBlock(mainSrc)
    expect(block).not.toBe('')
    const mutated = mainSrc.replace(block, '')
    expect(mutated).not.toBe(mainSrc)
    expect(routeBlock(mutated)).toBe('')
    expect(mutated).not.toContain("path: '/content/collect'")
  })

  it('⑧ 视图三态与写入口齐备：AsyncState/EmptyState/DataTable/Pagination 本地分页、删除二次确认文案如实', () => {
    expect(viewSrc).toContain('<AsyncState')
    expect(viewSrc).toContain('<EmptyState v-if="rows.length === 0" title="还没有收藏任何内容" description="在浏览页或内容详情点收藏后会出现在这里" />')
    expect(viewSrc).toContain('<DataTable')
    expect(viewSrc, 't581: prop 级注入证明裸标签断言不够').toContain(':rows="pagedRows"')
    expect(viewSrc).toContain('const total = computed(() => rows.value.length)')
    expect(viewSrc).toContain(':total="total"')
    expect(viewSrc).toContain('<ConfirmDialog')
    expect(viewSrc).toContain('删除后不可恢复：链接仍可访问，但不会再出现在这个列表里')
    expect(viewSrc).toContain('该链接已在收藏里')
    expect(viewSrc).toContain('已加入收藏')
  })
})
