// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { PC_DOMAINS, TARGET_IA_ROUTES, pcPrimaryNavGroups } from './pcPrimaryNav'

describe('PC primary navigation (single authoritative model)', () => {
  it('六域任务页路径全部在目标 IA 路由全集内', () => {
    const itemPaths = pcPrimaryNavGroups.flatMap((group) => group.items.map((item) => item.path))
    expect(itemPaths.length).toBeGreaterThan(0)
    for (const p of itemPaths) expect(TARGET_IA_ROUTES).toContain(p)
  })

  it('日志与审计独立一级域，唯一权威路径 /admin/log-viewer', () => {
    expect(PC_DOMAINS).toContain('日志与审计')
    const audit = pcPrimaryNavGroups.find((group) => group.label === '日志与审计')
    expect(audit?.items.map((item) => item.path)).toEqual(['/admin/log-viewer'])
    expect(TARGET_IA_ROUTES).toContain('/admin/log-viewer')
  })

  it('裁撤功能的旧路径与设计器中心不再存在于唯一导航源', () => {
    const all = JSON.stringify({ groups: pcPrimaryNavGroups, routes: TARGET_IA_ROUTES })
    for (const token of ['/studio', '/bbs', '/im', '/meeting', 'designer', '旧版', '/admin/logs']) {
      expect(all, token).not.toContain(token)
    }
    expect(all.startsWith('/app/')).toBe(false)
  })

  it('导航项无旧 /app 前缀', () => {
    const itemPaths = pcPrimaryNavGroups.flatMap((group) => group.items.map((item) => item.path))
    expect(itemPaths.every((p) => p.startsWith('/') && !p.startsWith('/app/'))).toBe(true)
  })
})
