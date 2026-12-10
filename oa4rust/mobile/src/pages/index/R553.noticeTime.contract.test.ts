// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t154 / R553：公告时间键名归一（后端 create_time → 前端 createTime）且模板时间到分钟；草稿箱时间同样到分钟。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatDateTime } from '../../utils/datetime'

const index = readFileSync(resolve(import.meta.dirname, 'index.vue'), 'utf8')
const draft = readFileSync(resolve(import.meta.dirname, '../draft/draft.vue'), 'utf8')

/** 从 index.vue 取真实的键名归一表达式（契约锁页面代码本身，不锁复制品）。 */
const NORMALIZE = /createTime: (row\.createTime \?\? row\.create_time \?\? row\.createTimeText)/
function normalize(source: string, row: Record<string, unknown>): unknown {
  const match = NORMALIZE.exec(source)
  if (!match) throw new Error('index.vue 缺少公告 createTime 键名归一')
  const fn = new Function('row', 'return (' + match[1] + ')') as (r: Record<string, unknown>) => unknown
  return fn(row)
}

const SERVER_ROW = { id: 'ann-1', title: '系统公告', create_time: '2026-12-10 17:03:14.702288' }

describe('H5 公告 / 草稿箱时间（R553）', () => {
  it('① 蛇形 create_time 归一成 createTime；已有 camel 值优先；createTimeText 兜底', () => {
    expect(normalize(index, SERVER_ROW)).toBe('2026-12-10 17:03:14.702288')
    expect(normalize(index, { createTime: 'camel', create_time: 'snake' })).toBe('camel')
    expect(normalize(index, { createTimeText: 'text-fallback' })).toBe('text-fallback')
  })

  it('② 公告速览与详情的时间都走 formatDateTime 到分钟，不再裸插值', () => {
    expect(index).toContain("import { formatDateTime } from '@/utils/datetime'")
    expect(index).toContain('{{ formatDateTime(n.createTime) }}')
    expect(index).toContain('{{ formatDateTime(viewNotice.createTime) }}')
    expect(index).not.toContain('{{ n.createTime }}')
    expect(index).not.toContain('{{ viewNotice.createTime }}')
    expect(formatDateTime('2026-12-10 17:03:14.702288')).toBe('2026-12-10 17:03')
  })

  it('③ R42:100 锁定的短日期表达式逐字保留，归一后显示 2026-12-10', () => {
    expect(index).toContain("{{ (n.createTime || '').slice(0, 10) }}")
    const createTime = normalize(index, SERVER_ROW) as string
    expect((createTime || '').slice(0, 10)).toBe('2026-12-10')
  })

  it('④ 草稿箱更新时间到分钟，空值仍回「—」，不另写格式化', () => {
    expect(draft).toContain("import { formatDateTime } from '@/utils/datetime'")
    expect(draft).toContain("return text ? formatDateTime(text) : '—'")
    expect(draft).not.toMatch(/function fmt/)
    expect(draft).not.toContain('toLocaleString(')
    expect(formatDateTime('2026-12-10 09:44:13.727996')).toBe('2026-12-10 09:44')
  })

  it('反证① 删掉键名归一：同一判据失守，createTime 不再有值', () => {
    const hasNormalization = (source: string): boolean => NORMALIZE.test(source)
    expect(hasNormalization(index)).toBe(true)
    const mutated = index.replace(/createTime: row\.createTime \?\? row\.create_time \?\? row\.createTimeText/, 'createTime: row.createTime')
    expect(mutated).not.toBe(index)
    expect(hasNormalization(mutated)).toBe(false)
    const missing: string | undefined = undefined
    expect((missing || '').slice(0, 10)).toBe('')
  })

  it('反证② 模板改回 {{ n.createTime }}：② 的断言必须失守', () => {
    const hasFormatted = (source: string): boolean => source.includes('{{ formatDateTime(n.createTime) }}')
    expect(hasFormatted(index)).toBe(true)
    const mutated = index.replace('{{ formatDateTime(n.createTime) }}', '{{ n.createTime }}')
    expect(hasFormatted(mutated)).toBe(false)
  })

  it('反证③ 草稿箱改回直出：微秒泄漏，④ 的断言必须失守', () => {
    const hasFormattedTime = (source: string): boolean => source.includes("return text ? formatDateTime(text) : '—'")
    expect(hasFormattedTime(draft)).toBe(true)
    const mutated = draft.replace("return text ? formatDateTime(text) : '—'", "return text || '—'")
    expect(hasFormattedTime(mutated)).toBe(false)
    expect('2026-12-10 09:44:13.727996+08').toMatch(/\.\d{3,}/)
  })
})
