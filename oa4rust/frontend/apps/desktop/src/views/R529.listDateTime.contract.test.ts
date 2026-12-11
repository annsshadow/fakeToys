// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t143 渲染级契约：五个列表/卡片的时间列必须走 utils/date 的 formatBusinessDateTime
 * （YYYY-MM-DD HH:mm），空值回落各自占位（列表「—」、日历留言「时间未知」）。
 * 做法：从源码取出真实的 mustache 表达式，用真实格式化器求值断言；
 * 反证对同一表达式做三种变异（直出 createTime / 换成截秒 / 去掉空值回落），证明正向断言会红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { formatBusinessDateTime } from '../utils/date'

const VDIR = import.meta.dirname
const RAW = '2026-11-25 12:49:21.785622+08'
const MINUTE = '2026-11-25 12:49'

type Case = { file: string; varName: string; fallback: string }

const CASES: Case[] = [
  { file: 'WorkbenchToday.vue', varName: 'item', fallback: '—' },
  { file: 'CalendarApp.vue', varName: 'm', fallback: '时间未知' },
  { file: 'StartProcessView.vue', varName: 'p', fallback: '—' },
  { file: 'StartedWorkView.vue', varName: 'w', fallback: '—' },
  { file: 'WorkbenchTodo.vue', varName: 'row', fallback: '—' },
]

function source(file: string): string {
  return readFileSync(resolve(VDIR, file), 'utf8')
}

/** 取源码里第一个引用 <var>.createTime 的 mustache 表达式（去掉 {{ }}）。 */
function renderExpr(src: string, varName: string): string {
  for (const match of src.matchAll(/\{\{([\s\S]*?)\}\}/g)) {
    if (new RegExp('\\b' + varName + '\\.createTime\\b').test(match[1])) return match[1].trim()
  }
  return ''
}

/** 在受控作用域里求值渲染表达式：只注入格式化器、行对象与显式给出的变异辅助函数。 */
function evaluate(expr: string, varName: string, row: Record<string, unknown>, extra: Record<string, unknown> = {}): string {
  const names = ['formatBusinessDateTime', varName, ...Object.keys(extra)]
  const values = [formatBusinessDateTime, row, ...Object.values(extra)]
  const fn = new Function(...names, 'return (' + expr + ')') as (...args: unknown[]) => string
  return fn(...values)
}

describe('t143 列表时间统一到分钟', () => {
  for (const c of CASES) {
    it(`${c.file}：渲染 YYYY-MM-DD HH:mm，空值回落「${c.fallback}」`, () => {
      const src = source(c.file)
      const expr = renderExpr(src, c.varName)
      expect(expr, '未找到引用 ' + c.varName + '.createTime 的插值').not.toBe('')
      expect(expr, '未复用 formatBusinessDateTime').toContain('formatBusinessDateTime')
      expect(expr, '缺少空值回落').toMatch(/\?[\s\S]*:|\|\|/)
      expect(src, '仍直出 createTime').not.toMatch(new RegExp('\\{\\{\\s*' + c.varName + '\\.createTime\\s*(\\?\\?|\\|\\|)'))
      const rendered = evaluate(expr, c.varName, { createTime: RAW })
      expect(rendered).toBe(MINUTE)
      expect(rendered, '仍有秒级三连').not.toMatch(/\d{2}:\d{2}:\d{2}/)
      expect(rendered, '仍有微秒小数').not.toMatch(/\.\d+/)
      expect(rendered, '仍带时区后缀').not.toContain('+08')
      expect(evaluate(expr, c.varName, { createTime: null }), '空值未回落').toBe(c.fallback)
      expect(evaluate(expr, c.varName, { createTime: '' }), '空串未回落').toBe(c.fallback)
    })
  }

  it('StartProcessView：列表映射与模板同源，截秒函数 toSecond 已删除', () => {
    const src = source('StartProcessView.vue')
    expect(src).not.toContain('function toSecond')
    expect(src).toMatch(/createTime: row\.createTime \? formatBusinessDateTime\(row\.createTime\) : ''/)
  })
})

describe('t143 反证：同一表达式被变异后正向守卫生效', () => {
  const toSecond = (value: unknown): string => String(value ?? '').replace(/\.\d+/, '')
  const guard = (src: string, extra: Record<string, unknown> = {}): string => {
    const expr = renderExpr(src, 'p')
    if (!expr) return '未找到时间插值'
    if (!expr.includes('formatBusinessDateTime')) return '未走统一格式化器'
    if (!/\?[\s\S]*:|\|\|/.test(expr)) return '缺少空值回落'
    const rendered = evaluate(expr, 'p', { createTime: RAW }, extra)
    if (/\d{2}:\d{2}:\d{2}/.test(rendered)) return '仍带秒'
    if (rendered !== MINUTE) return '格式不符'
    if (evaluate(expr, 'p', { createTime: null }, extra) !== '—') return '空值未回落'
    return ''
  }

  it('基线：真实源码通过', () => {
    expect(guard(source('StartProcessView.vue'))).toBe('')
  })

  it('反证①：时间列改回直出 createTime', () => {
    const src = source('StartProcessView.vue')
    const mutated = src.replace(renderExpr(src, 'p'), "p.createTime || '—'")
    expect(mutated).not.toBe(src)
    expect(guard(mutated), '直出后守卫必须失败').not.toBe('')
    expect(evaluate(renderExpr(mutated, 'p'), 'p', { createTime: RAW })).toContain('12:49:21')
  })

  it('反证②：formatBusinessDateTime 换成截秒 toSecond', () => {
    const src = source('StartProcessView.vue')
    const mutated = src.replace(renderExpr(src, 'p'), "toSecond(p.createTime) || '—'")
    expect(guard(mutated, { toSecond }), '截秒后守卫必须失败').not.toBe('')
    expect(evaluate(renderExpr(mutated, 'p'), 'p', { createTime: RAW }, { toSecond })).toMatch(/\d{2}:\d{2}:\d{2}/)
  })

  it('反证③：去掉空值回落', () => {
    const src = source('StartProcessView.vue')
    const mutated = src.replace(renderExpr(src, 'p'), 'formatBusinessDateTime(p.createTime)')
    expect(guard(mutated), '去掉回落守卫必须失败').not.toBe('')
    expect(evaluate(renderExpr(mutated, 'p'), 'p', { createTime: null })).not.toBe('—')
  })
})
