// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t153 / R552：内容审核页按信封解包待审列表（不再恒空），详情时间统一走共享 formatDateTime。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatDateTime } from '../../utils/datetime'

const review = readFileSync(resolve(import.meta.dirname, 'review.vue'), 'utf8')

/** 从 review.vue 取出真实解包表达式（契约锁的是页面代码本身，不是复制品）。 */
function unpackExpression(source: string): string {
  const match = /const rowsRaw = (.+)$/m.exec(source)
  if (!match) throw new Error('review.vue 缺少 rowsRaw 解包表达式')
  return match[1]
}

function unpack(source: string, payload: unknown): unknown[] {
  const fn = new Function('payload', 'const envelope = payload; return (' + unpackExpression(source) + ')') as (p: unknown) => unknown[]
  return fn(payload)
}

const ENVELOPE_ROWS = [{ id: 'u3-batch-doc-1' }, { id: 'u2test-doc-comment' }, { id: 'test-doc-crud-001' }]

describe('H5 内容审核页列表解包与详情时间（R552）', () => {
  it('① 信封对象与裸数组都能解出待审行，非数组/空对象解出空数组', () => {
    expect(unpack(review, { success: true, data: ENVELOPE_ROWS })).toEqual(ENVELOPE_ROWS)
    expect(unpack(review, ENVELOPE_ROWS)).toEqual(ENVELOPE_ROWS)
    expect(unpack(review, {})).toEqual([])
    expect(unpack(review, { data: 'not-an-array' })).toEqual([])
    expect(unpack(review, null)).toEqual([])
  })

  it('② 旧的裸数组硬解包已移除，双兼容分支都在', () => {
    expect(review).not.toContain('Array.isArray(result)')
    expect(review).toContain('Array.isArray(payload)')
    expect(review).toContain('Array.isArray(envelope?.data)')
    expect(review).toContain('envelope.data')
  })

  it('③ 空态只在真的 0 行时出现，且排在 loading/error 之后、列表之前', () => {
    const loadingAt = review.indexOf('v-if="loading"')
    const errorAt = review.indexOf('v-else-if="error"')
    const emptyAt = review.indexOf('v-else-if="!rows.length"')
    const listAt = review.indexOf('v-else class="o2-list"')
    expect(loadingAt).toBeGreaterThan(-1)
    expect(errorAt).toBeGreaterThan(loadingAt)
    expect(emptyAt).toBeGreaterThan(errorAt)
    expect(listAt).toBeGreaterThan(emptyAt)
    expect(review).toContain('<text>暂无待审文档</text>')
    expect(review).toContain('<text class="o2-empty-hint">来源：内容中心待审列表</text>')
  })

  it('④ 详情创建时间走共享 formatDateTime，不另写第三份 fmtTime（#654）', () => {
    expect(review).toContain("import { formatDateTime } from '@/utils/datetime'")
    expect(review).toMatch(/formatDateTime\(String\(selected\.create_time \?\? selected\.createTime \?\? ''\)\)/)
    expect(review).toContain('>创建时间<')
    expect(review).toContain('selected.category_name ?? selected.categoryName')
    expect(review).not.toMatch(/function fmtTime/)
    expect(review).not.toContain('toLocaleString(')
    expect(formatDateTime('2026-12-10 09:12:18.500055')).toBe('2026-12-10 09:12')
  })

  it('反证① 解包只认裸数组：信封对象解不出任何行', () => {
    const mutated = review.replace(/const rowsRaw = .+$/m, 'const rowsRaw = Array.isArray(payload) ? payload : []')
    expect(mutated).not.toBe(review)
    expect(unpack(review, { success: true, data: ENVELOPE_ROWS })).toEqual(ENVELOPE_ROWS)
    expect(unpack(mutated, { success: true, data: ENVELOPE_ROWS })).toEqual([])
  })

  it('反证② 详情时间改回直出：原始串带微秒，formatDateTime 输出分钟精度', () => {
    const raw = '2026-12-10 09:12:18.500055'
    const usesFormatted = (source: string): boolean =>
      /formatDateTime\(String\(selected\.create_time \?\? selected\.createTime \?\? ''\)\)/.test(source)
    expect(usesFormatted(review)).toBe(true)
    const mutated = review.replace(
      /formatDateTime\(String\(selected\.create_time \?\? selected\.createTime \?\? ''\)\)/,
      "String(selected.create_time ?? selected.createTime ?? '')",
    )
    expect(mutated).not.toBe(review)
    expect(usesFormatted(mutated)).toBe(false)
    expect(raw).toMatch(/\.\d{3,}/)
    expect(formatDateTime(raw)).not.toMatch(/\.\d{3,}/)
  })

  it('反证③ 空态文案被改掉：同一断言必须失守', () => {
    const hasEmptyCopy = (source: string): boolean =>
      source.includes('<text>暂无待审文档</text>') && source.includes('来源：内容中心待审列表')
    expect(hasEmptyCopy(review)).toBe(true)
    const mutated = review.replace('暂无待审文档', '暂无内容').replace('来源：内容中心待审列表', '来源：内容中心')
    expect(hasEmptyCopy(mutated)).toBe(false)
  })
})
