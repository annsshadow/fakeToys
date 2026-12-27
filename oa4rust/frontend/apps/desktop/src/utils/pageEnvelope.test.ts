// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { unwrapPage } from './pageEnvelope'

const ROWS = [{ id: 'a' }, { id: 'b' }, { id: 'c' }]

describe('unwrapPage 分页信封统一拆包', () => {
  it('单层信封（真机 legacy_success）：rows 取 data 数组，total 取根级 count', () => {
    const page = unwrapPage({ data: ROWS, count: 137, size: 0, type: 'success' })
    expect(page.rows).toEqual(ROWS)
    expect(page.total).toBe(137)
  })

  it('嵌套信封：rows 取 data.data，total 取 data.count', () => {
    const page = unwrapPage({ data: { data: ROWS, count: 25 } })
    expect(page.rows).toEqual(ROWS)
    expect(page.total).toBe(25)
  })

  it('嵌套 data.count 与根级 count 同时存在时，嵌套优先（历史双信封口径）', () => {
    const page = unwrapPage({ data: { data: ROWS, count: 55 }, count: 99 })
    expect(page.total).toBe(55)
  })

  it('缺失 count 时逐层下探 total（data.total → 根 total）', () => {
    expect(unwrapPage({ data: { data: ROWS, total: 88 } }).total).toBe(88)
    expect(unwrapPage({ total: 99, data: { data: ROWS } }).total).toBe(99)
  })

  it('信封无 count/total 时 total 为 null，绝不用 rows.length 冒充', () => {
    const page = unwrapPage({ data: ROWS, type: 'success' })
    expect(page.rows).toEqual(ROWS)
    expect(page.total).toBeNull()
  })

  it('count 非数字（abc/null/NaN/Infinity）视为缺失', () => {
    expect(unwrapPage({ data: ROWS, count: 'abc' }).total).toBeNull()
    expect(unwrapPage({ data: ROWS, count: null }).total).toBeNull()
    expect(unwrapPage({ data: ROWS, count: Number.NaN }).total).toBeNull()
    expect(unwrapPage({ data: ROWS, count: Number.POSITIVE_INFINITY }).total).toBeNull()
  })

  it('count 为 0 且 data 为空数组时保留 0（空页是真实总数）', () => {
    expect(unwrapPage({ data: [], count: 0 }).total).toBe(0)
  })

  it('空数组但 count>0 仍返回真实总数', () => {
    expect(unwrapPage({ data: [], count: 42 }).total).toBe(42)
  })

  it('裸数组 / 非对象输入：rows 安全返回，total 为 null', () => {
    expect(unwrapPage(ROWS)).toEqual({ rows: ROWS, total: null })
    expect(unwrapPage(null)).toEqual({ rows: [], total: null })
    expect(unwrapPage(undefined)).toEqual({ rows: [], total: null })
    expect(unwrapPage('oops')).toEqual({ rows: [], total: null })
  })

  it('data 为空对象 / 无 data 字段时返回空 rows，不抛异常', () => {
    expect(unwrapPage({ data: {} })).toEqual({ rows: [], total: null })
    expect(unwrapPage({ rows: ROWS, total: 3 })).toEqual({ rows: ROWS, total: 3 })
  })
})
