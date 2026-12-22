// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R505 空值兜底统一口径（t64）。
 * 真机证据：/org/person/65dd… 的「部门」整格空白 —— unit_id 是脏值，后端 LEFT JOIN 不到
 * 按合同返回 unitName:""，而前端 `?? '—'` 只拦 null/undefined，空串原样渲染成空白。
 * 本契约锁 textOrDash：null/undefined/空串/全空白 → '—'；0 与 false 不能被当空值吞掉。
 *
 * t706：反证用例改为纯行为（不再读源码）；人员详情族的源码断言保留但改成格式无关正则
 * （空值兜底是模板渲染，真挂载 PersonDetailView 需要 sdk/vue-query/router/session
 * mock harness，超出本族范围）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { textOrDash } from '../utils/display'

const PERSON_DETAIL_VUE = resolve(import.meta.dirname, '../views/PersonDetailView.vue')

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

  it('人员详情五字段均走 textOrDash，不再有裸 ?? 空值兜底', () => {
    const view = readFileSync(PERSON_DETAIL_VUE, 'utf8')
    // 格式无关：只断言「表达式用了 textOrDash 包住 detail.<字段>」，容忍空白/引号。
    for (const expr of [
      /textOrDash\(\s*detail\.name\s*\?\?\s*detail\.userName\s*\)/,
      /textOrDash\(\s*detail\.person\s*\?\?\s*detail\.credential\s*\)/,
      /textOrDash\(\s*detail\.unitName\s*\?\?\s*detail\.unit\s*\)/,
      /textOrDash\(\s*detail\.cell\s*\?\?\s*detail\.phone\s*\)/,
      /textOrDash\(\s*detail\.email\s*\)/,
    ]) {
      expect(view, '缺少 ' + expr).toMatch(expr)
    }
    expect(view, '不应再有裸 ?? 空值兜底').not.toMatch(/\?\?\s*['"]—['"]/)
  })

  it('反证：只判 null/undefined 的朴素实现必失守', () => {
    // 纯行为反证（不读源码）：朴素实现与 textOrDash 在同一组边界上必须分道。
    const naive = (value: unknown) => (value === null || value === undefined ? '—' : String(value))
    expect(naive(''), '空串未被兜底').not.toBe('—')
    expect(naive('   '), '全空白未被兜底').not.toBe('—')
    expect(naive(0), '0 不能被吞').toBe('0')
    expect(() => expect(naive('')).toBe(textOrDash('')), '正断言必须能抓住该实现').toThrow()
  })
})
