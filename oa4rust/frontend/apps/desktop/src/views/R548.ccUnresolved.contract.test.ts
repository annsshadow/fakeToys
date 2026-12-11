// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R548（t179）抄送结果如实反映被跳过人员契约：
 *  - unresolvedList 缺失/非数组按 0 处理；
 *  - 文案三态：有 created → 已抄送；created=0 且有 unresolved → 未新增抄送：N 人未关联登录账号，已跳过；全 0 → 原文案；
 *  - 被跳过人员姓名从 ccSelected 快照反查，最多 5 个，超出「等 N 人」；
 *  - 抽屉说明补充「未关联登录账号的人会被跳过」。
 * 正向 5 条 + 变异反证 3 条（基线计数与变异后 passed/failed 计数均断言）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW = resolve(import.meta.dirname, './StartedWorkView.vue')
const SRC = readFileSync(VIEW, 'utf8')

function fnSource(src: string, name: string): string {
  const start = src.indexOf('function ' + name + '(')
  if (start < 0) return ''
  const end = src.indexOf('\n}', start)
  return end < 0 ? '' : src.slice(start, end + 2)
}
function resultText(src: string, created: number, existed: number, unresolved: number, names: string[]): string {
  const code = fnSource(src, 'ccNameList') + '\n' + fnSource(src, 'ccResultText')
  if (!code.trim()) throw new Error('抄送文案函数缺失')
  // 源码是 TypeScript：剥掉参数与返回类型标注后才能交给 new Function 求值。
  const js = code.replace(/: string\[\]/g, '').replace(/: number/g, '').replace(/: string/g, '')
  const fn = new Function('created', 'existed', 'unresolved', 'names', js + '\nreturn ccResultText(created, existed, unresolved, names)')
  return String(fn(created, existed, unresolved, names))
}
const PARSE_RE = /Array\.isArray\(payload\.unresolvedList\) \? payload\.unresolvedList : \[\]/
function parseExpr(src: string): string {
  const line = src.split('\n').find((l) => /const unresolvedList\b/.test(l)) ?? ''
  const matched = line.match(PARSE_RE)
  if (matched) return matched[0]
  // 变异体可能整体替换右侧表达式：仍取等号右侧求值，让守卫按行为判红而不是按「找不到」判红。
  const eq = line.indexOf('=')
  return eq >= 0 ? line.slice(eq + 1).trim() : ''
}
function parseUnresolved(src: string, payload: unknown): unknown[] {
  const expr = parseExpr(src)
  if (!expr) throw new Error('unresolvedList 解析缺失')
  return new Function('payload', 'return (' + expr + ')')(payload) as unknown[]
}

function gParse(src: string): void {
  if (parseUnresolved(src, {}).length !== 0) throw new Error('缺失时未按 0 处理')
  if (parseUnresolved(src, { unresolvedList: [{ id: 'u-1' }, { id: 'u-2' }] }).length !== 2) throw new Error('未读取 unresolvedList')
}
function gCreated(src: string): void {
  const text = resultText(src, 1, 0, 2, ['张三', '李四'])
  if (!text.includes('已抄送 1 人')) throw new Error('有新增时未报已抄送：' + text)
  if (!text.includes('；2 人未关联登录账号，已跳过')) throw new Error('未说明被跳过：' + text)
  if (!text.includes('（张三、李四）')) throw new Error('未列出被跳过人员：' + text)
}
function gOnlyUnresolved(src: string): void {
  const text = resultText(src, 0, 1, 2, ['张三', '李四'])
  if (!text.startsWith('未新增抄送：2 人未关联登录账号，已跳过')) throw new Error('无新增时未先说明跳过：' + text)
  if (!text.includes('；1 人此前已在抄送中')) throw new Error('丢了已在抄送中的说明：' + text)
}
function gAllZero(src: string): void {
  const text = resultText(src, 0, 0, 0, [])
  if (text !== '未新增抄送（0 人此前已在抄送中）') throw new Error('全 0 时文案变了：' + text)
}
function gNames(src: string): void {
  const five = ['a1', 'a2', 'a3', 'a4', 'a5']
  const text5 = resultText(src, 0, 0, 5, five)
  for (const n of five) if (!text5.includes(n)) throw new Error('5 人未全列：' + text5)
  if (text5.includes('等 ')) throw new Error('5 人不该折叠：' + text5)
  const seven = ['b1', 'b2', 'b3', 'b4', 'b5', 'b6', 'b7']
  const text7 = resultText(src, 0, 0, 7, seven)
  if (!text7.includes('等 7 人')) throw new Error('超出未折叠：' + text7)
  for (const n of seven.slice(0, 5)) if (!text7.includes(n)) throw new Error('前 5 个未列：' + text7)
  if (text7.includes('b6') || text7.includes('b7')) throw new Error('超出 5 个仍逐个列出：' + text7)
}
function gDrawer(src: string): void {
  if (!src.includes('未关联登录账号的人会被跳过')) throw new Error('抽屉说明未补跳过提示')
}

const GUARDS = [gParse, gCreated, gOnlyUnresolved, gAllZero, gNames, gDrawer]
function score(src: string): { passed: number; failed: number; reasons: string[] } {
  let passed = 0
  let failed = 0
  const reasons: string[] = []
  for (const guard of GUARDS) {
    try { guard(src); passed++ } catch (error) { failed++; reasons.push(error instanceof Error ? error.message : String(error)) }
  }
  return { passed, failed, reasons }
}

describe('R548 抄送被跳过人员：正向', () => {
  it('①unresolvedList 缺失或非数组按 0 处理', () => {
    expect(() => gParse(SRC)).not.toThrow()
  })

  it('②有新增时保留原句并追加跳过说明与姓名', () => {
    expect(() => gCreated(SRC)).not.toThrow()
  })

  it('③无新增但有跳过时先说明跳过，再补已在抄送中', () => {
    expect(() => gOnlyUnresolved(SRC)).not.toThrow()
  })

  it('④全 0 时文案与改前一致', () => {
    expect(() => gAllZero(SRC)).not.toThrow()
  })

  it('⑤姓名最多 5 个，超出「等 N 人」；抽屉说明已补跳过提示', () => {
    expect(() => gNames(SRC)).not.toThrow()
    expect(() => gDrawer(SRC)).not.toThrow()
  })
})

describe('R548 变异反证', () => {
  it('⑥忽略 unresolvedList → 判红', () => {
    expect(score(SRC)).toEqual({ passed: 6, failed: 0, reasons: [] })
    const mutated = SRC.replace(PARSE_RE, '[]')
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 5, failed: 1 })
    expect(after.reasons).toEqual(['未读取 unresolvedList'])
  })

  it('⑦有 unresolved 仍报「已抄送 N 人」→ 判红', () => {
    const mutated = SRC.replace('if (created > 0) {', 'if (created >= 0) {')
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 4, failed: 2 })
    expect(after.reasons[0]).toContain('无新增时未先说明跳过')
    expect(after.reasons[1]).toContain('全 0 时文案变了')
  })

  it('⑧删掉跳过名单 → 判红', () => {
    const mutated = SRC.replace("const who = names.length ? `（${ccNameList(names)}）` : ''", "const who = ''")
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 4, failed: 2 })
    expect(after.reasons[0]).toContain('未列出被跳过人员')
    expect(after.reasons[1]).toContain('5 人未全列')
  })
})
