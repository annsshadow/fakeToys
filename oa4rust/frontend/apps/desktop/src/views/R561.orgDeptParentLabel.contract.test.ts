// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R561（t181）组织通讯录父部门提示契约：
 *  - deptParentLabel：未选中/选中顶级 → '顶级'；有父部门 → 父部门名，查不到回落 parentId，绝不回落选中 id；
 *  - 提示 p 内「父部门：」用 deptParentLabel，「当前选中：」段保留 id 兜底，T3:141 的 'unit-7' 断言仍绿；
 *  - 删除部门确认与结果用部门名，不再直出裸 UUID。
 * 正向 4 条 + 变异反证 3 条（基线 7/0，变异后各自贴 passed/failed 计数与判红原因）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const VIEW = resolve(import.meta.dirname, './OrgDirectoryView.vue')
const SRC = readFileSync(VIEW, 'utf8')

const hintLine = (src: string): string => src.split('\n').find((l) => l.includes('org-dept-parent-hint')) ?? ''
const confirmLine = (src: string): string => src.split('\n').find((l) => l.includes('确认删除部门')) ?? ''
const resultLine = (src: string): string => src.split('\n').find((l) => l.includes('已删除部门 ')) ?? ''
const parentExpr = (src: string): string => hintLine(src).match(/父部门：\{\{([^}]*)\}\}/)?.[1]?.trim() ?? ''
const selectedExpr = (src: string): string => hintLine(src).match(/\{\{([^{}]*selectedUnitId[^{}]*)\}\}/)?.[1]?.trim() ?? ''

/** 用源码里真实的 deptParentLabel computed 求值（computed 恒等 stub，查找函数注入假树）。 */
function evalParent(src: string, selected: string, row: Record<string, unknown> | null, names: Record<string, string>): string {
  const start = src.indexOf('const deptParentLabel')
  const end = src.indexOf('\n})', start)
  const block = start < 0 || end < 0 ? '' : src.slice(start, end + 3)
  if (!block) throw new Error('deptParentLabel 缺失')
  const fn = new Function('computed', 'selectedUnitId', 'findUnitRow', 'findUnitName', block + '\nreturn deptParentLabel')
  return String(fn((f: () => unknown) => f(), { value: selected }, () => row, (id: string) => names[id] ?? ''))
}
/** 求值「当前选中：」段的 mustache 表达式。 */
function evalSelected(src: string, name: string, id: string): string {
  const expr = selectedExpr(src)
  if (!expr) return ''
  return String(new Function('selectedUnitName', 'selectedUnitId', 'return (' + expr + ')')(name, id))
}
/** 求值「父部门：」段的 mustache 表达式。 */
function evalHintParent(src: string, id: string, parentLabel: string): string {
  const expr = parentExpr(src)
  if (!expr) return ''
  return String(new Function('deptParentLabel', 'selectedUnitId', 'return (' + expr + ')')(parentLabel, id))
}

function gTop(src: string): void {
  if (evalParent(src, '', null, {}) !== '顶级') throw new Error('未选中时父部门不是顶级')
  if (evalParent(src, 'unit-7', { id: 'unit-7' }, {}) !== '顶级') throw new Error('顶级部门时父部门不是顶级')
}
function gParentName(src: string): void {
  const got = evalParent(src, 'unit-7', { id: 'unit-7', parentId: 'unit-1' }, { 'unit-1': '总公司' })
  if (got !== '总公司') throw new Error('有父部门时未显示父名：' + got)
}
function gFallback(src: string): void {
  const got = evalParent(src, 'unit-7', { id: 'unit-7', parent_id: 'missing-9' }, {})
  if (got === 'unit-7') throw new Error('父部门回落成选中部门自己')
  if (got !== 'missing-9') throw new Error('父名查不到时未回落 parentId：' + got)
}
function gHintParent(src: string): void {
  if (!parentExpr(src)) throw new Error('父部门提示缺失')
  if (parentExpr(src) !== 'deptParentLabel') throw new Error('父部门未使用 deptParentLabel')
  if (evalHintParent(src, 'unit-7', '总公司') === 'unit-7') throw new Error('父部门仍是选中部门自己')
}
function gSelectedId(src: string): void {
  const text = evalSelected(src, '研发部', 'unit-7')
  if (!text.includes('unit-7')) throw new Error('当前选中段缺失或未带 id 兜底（T3:141 的 unit-7 断言必红）：' + text)
}
function gConfirm(src: string): void {
  const line = confirmLine(src)
  if (!line) throw new Error('删除确认缺失')
  if (!line.includes('findUnitName(selectedUnitId)')) throw new Error('删除确认未显示部门名')
}
function gResult(src: string): void {
  const line = resultLine(src)
  if (!line) throw new Error('删除结果缺失')
  if (line.includes("'已删除部门 ' + removedId")) throw new Error('删除结果仍是裸 id')
  if (!line.includes("'已删除部门 ' + removedName")) throw new Error('删除结果未用部门名')
}

const GUARDS = [gTop, gParentName, gFallback, gHintParent, gSelectedId, gConfirm, gResult]
function score(src: string): { passed: number; failed: number; reasons: string[] } {
  let passed = 0
  let failed = 0
  const reasons: string[] = []
  for (const guard of GUARDS) {
    try { guard(src); passed++ } catch (error) { failed++; reasons.push(error instanceof Error ? error.message : String(error)) }
  }
  return { passed, failed, reasons }
}

describe('R561 通讯录父部门提示：正向', () => {
  it('①未选中或选中顶级部门时显示「顶级」', () => {
    expect(() => gTop(SRC)).not.toThrow()
  })

  it('②选中子部门时显示父部门名称', () => {
    expect(() => gParentName(SRC)).not.toThrow()
  })

  it('③父部门名查不到时回落 parentId 原值，绝不回落选中部门自己', () => {
    expect(() => gFallback(SRC)).not.toThrow()
  })

  it('④提示段与删除文案：当前选中仍带 id 兜底，删除确认/结果用部门名', () => {
    expect(() => gHintParent(SRC)).not.toThrow()
    expect(() => gSelectedId(SRC)).not.toThrow()
    expect(() => gConfirm(SRC)).not.toThrow()
    expect(() => gResult(SRC)).not.toThrow()
  })
})

describe('R561 变异反证（基线 7 passed / 0 failed）', () => {
  it('⑤把父部门改回 selectedUnitId → 判红', () => {
    expect(score(SRC)).toEqual({ passed: 7, failed: 0, reasons: [] })
    const mutated = SRC.replace('{{ deptParentLabel }}', "{{ selectedUnitId || '顶级' }}")
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 6, failed: 1 })
    expect(after.reasons).toEqual(['父部门未使用 deptParentLabel'])
  })

  it('⑥删掉「当前选中」段 → 判红（T3:141 必红）', () => {
    const segment = hintLine(SRC).match(/<template v-if="selectedUnitId">.*<\/template>/)?.[0] ?? ''
    expect(segment).not.toBe('')
    const mutated = SRC.replace(segment, '')
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 6, failed: 1 })
    expect(after.reasons).toEqual(['当前选中段缺失或未带 id 兜底（T3:141 的 unit-7 断言必红）：'])
  })

  it('⑦删除结果改回裸 id → 判红', () => {
    const mutated = SRC.replace("'已删除部门 ' + removedName", "'已删除部门 ' + removedId")
    expect(mutated).not.toBe(SRC)
    const after = score(mutated)
    expect({ passed: after.passed, failed: after.failed }).toEqual({ passed: 6, failed: 1 })
    expect(after.reasons).toEqual(['删除结果仍是裸 id'])
  })
})
