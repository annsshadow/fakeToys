// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { TARGET_IA_ROUTES, pcPrimaryNavGroups, studioNav } from './pcPrimaryNav'

describe('PC primary navigation paths (t8)', () => {
  it('uses semantic /studio routes without /app prefix', () => {
    expect(studioNav.path).toBe('/studio')
    expect(studioNav.children.map((child) => child.path)).toContain('/studio/process')
    expect(TARGET_IA_ROUTES).toContain('/studio/config')
    // 负向守卫：断言路由已去旧前缀（保留旧字面用于验证重构成功）
    expect(TARGET_IA_ROUTES.some((route) => route.startsWith('/app/'))).toBe(false)
  })

  it('keeps primary nav items on the routes registered by desktop', () => {
    const itemPaths = pcPrimaryNavGroups.flatMap((group) => group.items.map((item) => item.path))
    expect(itemPaths).toContain('/admin/logs')
    expect(itemPaths.every((p) => p.startsWith('/'))).toBe(true)
    // 负向守卫：断言导航项已去旧前缀
    expect(itemPaths.some((p) => p.startsWith('/app/'))).toBe(false)
  })
})
