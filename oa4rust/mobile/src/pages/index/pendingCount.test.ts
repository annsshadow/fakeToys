// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { PENDING_PAGE_SIZE, PENDING_PROBE_SIZE, pendingBadge, pendingBadgeValue } from './pendingCount'

describe('工作台待办计数（R149）', () => {
  it('未满哨兵页时展示真实条数', () => {
    expect(pendingBadge(0)).toEqual({ text: '0', overflow: false })
    expect(pendingBadge(1)).toEqual({ text: '1', overflow: false })
    expect(pendingBadge(49)).toEqual({ text: '49', overflow: false })
    expect(pendingBadge(50)).toEqual({ text: '50', overflow: false })
  })

  it('拿满哨兵页时展示 50+，不再把本页条数当成总数', () => {
    expect(PENDING_PAGE_SIZE).toBe(50)
    expect(PENDING_PROBE_SIZE).toBe(51)
    expect(pendingBadge(51)).toEqual({ text: '50+', overflow: true })
    expect(pendingBadge(200)).toEqual({ text: '50+', overflow: true })
  })

  it('拿不到数或非法值时展示占位符', () => {
    expect(pendingBadge(null)).toEqual({ text: '–', overflow: false })
    expect(pendingBadge(undefined)).toEqual({ text: '–', overflow: false })
    expect(pendingBadge(Number.NaN)).toEqual({ text: '–', overflow: false })
    expect(pendingBadge(-1)).toEqual({ text: '–', overflow: false })
  })

  it('徽标数值不把 50+ / – 解析成 0（wd-badge 只收数字）', () => {
    // Number('50+') 是 NaN，NaN || 0 又是 0：溢出时角落徽标反而消失。
    // wd-badge 在 value > max 时渲染 `max+`：51 + max=50 => '50+'，50 仍是 '50'。
    expect(pendingBadgeValue(50)).toBe(50)
    expect(pendingBadgeValue(51)).toBe(51)
    expect(pendingBadgeValue(200)).toBe(51)
    expect(pendingBadgeValue(12)).toBe(12)
    expect(pendingBadgeValue(0)).toBe(0)
    expect(pendingBadgeValue(null)).toBe(0)
    expect(pendingBadgeValue(Number.NaN)).toBe(0)
    expect(pendingBadgeValue(-1)).toBe(0)
  })

  it('页面徽标用数值 helper，不再 Number(展示文本)', () => {
    const source = readFileSync(resolve(import.meta.dirname, 'index.vue'), 'utf8')
    expect(source).not.toContain('Number(pendingBadgeText)')
    expect(source).toContain('pendingBadgeValue(total)')
    expect(source).toContain(':model-value="loading ? undefined : pendingBadgeCount"')
    expect(source).toContain(':max="PENDING_PAGE_SIZE"')
  })

  it('页面按哨兵页请求并展示格式化结果', () => {
    const source = readFileSync(resolve(import.meta.dirname, 'index.vue'), 'utf8')
    expect(source.split('\n').length).toBeGreaterThan(150)
    expect(source).toContain("from './pendingCount'")
    expect(source).toContain('pendingBadge')
    expect(source).toContain('const badge = pendingBadge(total)')
    expect(source).toContain('pendingBadgeText.value = badge.text')
    // 旧实现：固定请求 50 条，且把本页条数当总数直接展示。
    expect(source).not.toContain('processApi.pendingList(1, 50)')
    expect(source).toContain('processApi.pendingList(1, PENDING_PROBE_SIZE)')
    expect(source).toContain('{{ loading ?')
  })
})
