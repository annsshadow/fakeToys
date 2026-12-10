// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R505 空值兜底统一口径（t64）。
 * 真机证据：/org/person/65dd… 的「部门」整格空白 —— unit_id 是脏值，后端 LEFT JOIN 不到
 * 按合同返回 unitName:""，而前端 `?? '—'` 只拦 null/undefined，空串原样渲染成空白。
 * 本契约锁 textOrDash：null/undefined/空串/全空白 → '—'；0 与 false 不能被当空值吞掉。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { textOrDash } from '../utils/display'

const DISPLAY_TS = resolve(import.meta.dirname, '../utils/display.ts')
const PERSON_DETAIL_VUE = resolve(import.meta.dirname, '../views/PersonDetailView.vue')

// 从真实源码加载函数（用于反证）：只剥掉签名上的 TS 注解，函数体原样执行。
function loadTextOrDash(code: string): (value: unknown) => string {
  const start = code.indexOf('export function textOrDash')
  const end = code.indexOf('\n}', start) + 2
  const body = code
    .slice(start, end)
    .replace('export function textOrDash(value: unknown): string', 'function textOrDash(value)')
  return new Function(body + '\nreturn textOrDash')() as (value: unknown) => string
}

describe('R505 空值兜底 textOrDash', () => {
  it('空值统一回退「—」，数字 0 与布尔不被吞', () => {
    expect(textOrDash(null)).toBe('—')
    expect(textOrDash(undefined)).toBe('—')
    expect(textOrDash('')).toBe('—')
    expect(textOrDash('   ')).toBe('—')
    expect(textOrDash(0), '数字 0 不能被当空值吞掉').toBe('0')
    expect(textOrDash(false), '布尔 false 不能被当空值吞掉').toBe('false')
    expect(textOrDash('x')).toBe('x')
    expect(textOrDash('  x  ')).toBe('x')
  })

  it('人员详情五字段均走 textOrDash，不再有裸 ?? \'—\'', () => {
    const view = readFileSync(PERSON_DETAIL_VUE, 'utf8')
    for (const field of [
      'textOrDash(detail.name ?? detail.userName)',
      'textOrDash(detail.person ?? detail.credential)',
      'textOrDash(detail.unitName ?? detail.unit)',
      'textOrDash(detail.cell ?? detail.phone)',
      'textOrDash(detail.email)',
    ]) {
      expect(view, '缺少 ' + field).toContain(field)
    }
    expect(view, '不应再有裸 ?? \'—\'').not.toContain("?? '—'")
  })

  it('反证：把 textOrDash 改成只判 null/undefined 时必须失守', () => {
    const source = readFileSync(DISPLAY_TS, 'utf8')
    expect(loadTextOrDash(source)('   '), '加载器须真实可用').toBe('—')
    const anchor = "text === '' ? '—' : text"
    expect(source, '空白判断锚点须存在').toContain(anchor)
    const mutated = source.replace(anchor, 'text')
    expect(mutated, '反证注入须命中').not.toBe(source)
    const naive = loadTextOrDash(mutated)
    expect(naive(''), '空串未被兜底').toBe('')
    expect(naive('   '), '全空白未被兜底').toBe('')
    expect(() => expect(naive('')).toBe(textOrDash('')), '正断言必须能抓住该实现').toThrow()
  })
})
