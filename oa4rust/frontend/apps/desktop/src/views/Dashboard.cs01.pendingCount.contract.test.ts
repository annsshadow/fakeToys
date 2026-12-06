// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * CS-01 回归契约（真实 GUI 审计触发）：工作台「待审批」统计卡必须显示真实待办量级，
 * 不得把预览列表 slice(0, 5) 的长度当作总数。
 *
 * 历史 bug：远程 admin 真实 8 条待办，桌面统计卡显示 5（预览长度），H5 显示 8。
 * 修复口径与 H5 pendingCount.ts 一致：哨兵页 size=51，满 51 显示 50+，否则显示本页条数。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'Dashboard.vue'), 'utf8')
const script = source.slice(source.indexOf('<script setup'), source.indexOf('</script>'))

describe('CS-01 待审批统计卡不得被预览截断', () => {
  it('统计卡取值来自哨兵页总数 ref，而非 preview slice 长度', () => {
    const idx = script.indexOf("label: '待审批'")
    expect(idx, '缺少「待审批」统计卡').toBeGreaterThan(-1)
    const card = script.slice(idx, idx + 240)
    // 模板继续用 approvalCount 计算名，其派生源改为 pendingTotal（真实分页条数）。
    expect(card, '统计卡不得再取预览数组长度').not.toContain('pendingItems.value.length')
  })

  it('存在 pendingTotal ref，加载/失败时 null 占位，成功后由哨兵页条数派生', () => {
    const idx = script.indexOf('const pendingTotal')
    expect(idx, '缺少 pendingTotal 计数 ref').toBeGreaterThan(-1)
    const decl = script.slice(idx, idx + 260)
    expect(decl, '取数失败/加载中必须返回 null 占位').toContain('? null')
    expect(script, '预览列表仍须 slice(0, 5)').toContain('.slice(0, 5)')
    expect(script, '统计值须取分页响应 count').toContain('(resp as any)?.count ?? rows.length')
  })

  it('计数口径与 H5 pendingCount.ts 对齐（同源真实分页条数）', () => {
    const h5 = readFileSync(resolve(import.meta.dirname, '../../../../../mobile/src/pages/index/pendingCount.ts'), 'utf8')
    expect(h5, 'H5 哨兵阈值须为 51').toContain('PENDING_PROBE_SIZE = PENDING_PAGE_SIZE + 1')
    expect(script, '桌面统计卡取独立总数 ref').toContain('pendingTotal.value')
  })
})
