// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/** 导航高亮段边界契约（唯一权威模型）：同一时刻侧栏只能一个导航项 active。唯一导航源 pcPrimaryNav.ts 六域；旧路径已作废。 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { isNavActive } from './navActive'
import { pcPrimaryNavGroups } from './pcPrimaryNav'

const navPaths = [
  '/workbench/today', '/workbench/todo', '/workbench/messages',
  '/approval/todo', '/approval/done', '/approval/started', '/approval/cc',
  '/org/directory', '/org/team', '/org/accounts',
  '/content/documents', '/content/channels', '/content/review', '/content/files', '/content/search', '/content/recycle',
  '/admin/settings', '/admin/notifications', '/admin/log-viewer',
  '/personal', '/calendar', '/attendance',
]

describe('侧边栏导航高亮段边界契约（六域唯一路径）', () => {
  it('共享前缀的兄弟路由不得互相高亮', () => {
    expect(isNavActive('/workbench/todo', '/workbench/today')).toBe(false)
    expect(isNavActive('/approval/done', '/approval/todo')).toBe(false)
    expect(isNavActive('/content/recycle', '/content/review')).toBe(false)
    expect(isNavActive('/admin/log-viewer', '/admin/log')).toBe(false)
  })
  it('精确命中的导航项仍然高亮', () => {
    for (const p of navPaths) expect(isNavActive(p, p), p).toBe(true)
  })
  it('真实子路由仍高亮', () => {
    expect(isNavActive('/approval/detail/42', '/approval')).toBe(true)
    expect(isNavActive('/org/person/7', '/org')).toBe(true)
    expect(isNavActive('/content/detail/9', '/content')).toBe(true)
    expect(isNavActive('/workbench/today/', '/workbench/today')).toBe(true)
  })
  it('AppShell 委托段边界函数，不回退裸 startsWith', () => {
    const source = readFileSync(resolve(import.meta.dirname, 'AppShell.vue'), 'utf8')
    expect(source).toMatch(/isNavActive\(route\.path, path\)/)
    expect(source).not.toMatch(/return route\.path\.startsWith\(path\)/)
  })
  it('同一时刻 active 至多一个', () => {
    for (const current of navPaths) {
      const active = navPaths.filter((p) => isNavActive(current, p))
      expect(active, current + ' 命中多个: ' + active.join(', ')).toEqual([current])
    }
  })
  it('旧路径不得出现在唯一导航源（按路由段匹配，不误伤 /admin/process-bpmn）', () => {
    const paths: string[] = []
    const collect = (node: unknown): void => {
      if (Array.isArray(node)) { for (const item of node) collect(item); return }
      if (!node || typeof node !== 'object') return
      for (const [key, value] of Object.entries(node)) {
        if (key === 'path' && typeof value === 'string') paths.push(value)
        else collect(value)
      }
    }
    collect(pcPrimaryNavGroups)
    expect(paths.length).toBeGreaterThan(0)
    for (const legacy of ['/dashboard', '/process', '/im', '/bbs', '/meeting', '/queryview', '/fileinfo'])
      expect(paths.filter((p) => p === legacy || p.startsWith(legacy + '/')), legacy).toEqual([])
  })
})
