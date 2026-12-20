// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R611（t224）：桌面考勤「请假」卡必须消费 x_attendance_v2_leave 的真实请假行，
// 而不是明细表里不存在的 status='3'。守卫对真实源码提取函数后执行；反证对源码做变异后重跑全部守卫。
// @vitest-environment node

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(fileURLToPath(new URL('./AttendanceApp.vue', import.meta.url)), 'utf8')

function jsOf(src: string): string {
  const script = src.match(/<script setup[^>]*>([\s\S]*?)<\/script>/)?.[1] ?? ''
  return ts.transpileModule(script, {
    compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext },
  }).outputText
}

function extractFn(js: string, name: string): string {
  const i = js.indexOf('function ' + name + '(')
  if (i < 0) return ''
  const open = js.indexOf('{', i)
  let depth = 0
  for (let p = open; p < js.length; p++) {
    if (js[p] === '{') depth++
    else if (js[p] === '}') {
      depth--
      if (depth === 0) return js.slice(i, p + 1)
    }
  }
  return ''
}

type StatFn = (rows: any[], leaves?: unknown[]) => Array<{ label: string; value: number }>

function deriveFn(src: string): StatFn | null {
  const code = extractFn(jsOf(src), 'deriveAttendanceStats')
  return code ? (new Function(code + '; return deriveAttendanceStats;')() as StatFn) : null
}

function leaveInMonthFn(src: string): ((row: Record<string, unknown>, m: string) => boolean) | null {
  const js = jsOf(src)
  const prefix = extractFn(js, 'monthPrefixOf')
  const code = extractFn(js, 'isLeaveInMonth')
  if (!prefix || !code) return null
  return new Function(prefix + '\n' + code + '; return isLeaveInMonth;')() as (row: Record<string, unknown>, m: string) => boolean
}

// 接线断言用容忍空白/引号的正则：格式（空格、单双引号）变化不应判红，语义变化才判红。
const LEAVE_ROWS_REF_RE = /leaveRows\s*=\s*ref\s*<[^\n]*?>\s*\(\s*\[\s*\]\s*\)/
const LEAVE_ENDPOINT_RE = /api\.post\s*\(\s*['"]\/attendance\/assemble\/control\/v2\/leave\/list\/1\/size\/50['"]\s*,\s*\{\s*\}\s*\)/
const LEAVE_QUERY_KEY_RE = /queryKey\s*:\s*\[\s*['"]att['"]\s*,\s*['"]leaves['"]\s*,\s*month\s*\]/
const LEAVE_STATS_WIRING_RE = /deriveAttendanceStats\s*\(\s*records\.value\s*,\s*leaveRowsForMonth\.value\s*\)/

type Guard = { id: string; run: (src: string) => string }

const GUARDS: Guard[] = [
  {
    id: 'G1',
    run: (src) => {
      if (!LEAVE_ROWS_REF_RE.test(src)) return '缺少 leaveRows ref'
      if (!LEAVE_ENDPOINT_RE.test(src)) return '缺少请假列表端点调用'
      return ''
    },
  },
  {
    id: 'G2',
    run: (src) => (LEAVE_QUERY_KEY_RE.test(src) ? '' : '请假列表未按月重载'),
  },
  {
    id: 'G3',
    run: (src) => {
      const leaveInMonth = leaveInMonthFn(src)
      if (!leaveInMonth) return '缺少 isLeaveInMonth'
      if (!leaveInMonth({ start_time: '2026-10-30', end_time: '2026-11-02' }, '2026-11')) return '跨月请假未被计入'
      if (!leaveInMonth({ start_time: '2026-11-05', end_time: '2026-11-06' }, '2026-11')) return '当月请假未被计入'
      if (leaveInMonth({ start_time: '2026-10-01', end_time: '2026-10-05' }, '2026-11')) return '非本月请假被误计入'
      const counted = [{ start_time: '2026-10-30', end_time: '2026-11-02' }].filter((row) => leaveInMonth(row, '2026-11'))
      if (counted.length !== 1) return '跨月请假被重复计数：' + counted.length
      return ''
    },
  },
  {
    id: 'G4',
    run: (src) => {
      const derive = deriveFn(src)
      if (!derive) return '缺少 deriveAttendanceStats'
      const rows = [{ id: 'a', personName: '张三', date: '2026-11-01', status: 'normal' }]
      const leaveOf = (list: any[], leaves?: unknown[]) => derive(list, leaves).find((s) => s.label === '请假')?.value
      const withLeaves = leaveOf(rows, [{ id: 'l1' }, { id: 'l2' }])
      if (withLeaves !== 2) return '请假卡未消费真实请假行：期望 2，实际 ' + withLeaves
      if (leaveOf([{ id: 'b', personName: '李四', date: '2026-11-02', status: '3' }], []) !== 1) return '不传 leaves 时未保持 status=3 兼容口径'
      if (leaveOf(rows, []) !== 0) return '无请假行且无 status=3 时应为 0，实际 ' + leaveOf(rows, [])
      const labels = derive([], []).map((s) => s.label).join('/')
      if (labels !== '应出勤/实际出勤/迟到/请假') return '四卡顺序被改动：' + labels
      return ''
    },
  },
  {
    id: 'G5',
    run: (src) => (LEAVE_STATS_WIRING_RE.test(src) ? '' : '统计未消费当月请假行'),
  },
]

function failuresOf(src: string): string[] {
  const out: string[] = []
  for (const g of GUARDS) {
    const msg = g.run(src)
    if (msg) out.push(msg)
  }
  return out
}

function guard(id: string): Guard {
  const g = GUARDS.find((x) => x.id === id)
  if (!g) throw new Error('缺少守卫 ' + id)
  return g
}

describe('R611 考勤请假统计真实数据源（每个保留原意独立 it）', () => {
  it('基线：全部守卫通过', () => {
    expect(failuresOf(SRC)).toEqual([])
  })
  it('a. leaveRows ref 与真实请假端点（G1）', () => {
    expect(guard('G1').run(SRC)).toBe('')
  })
  it('b. month 变化触发请假列表按 queryKey 重载（G2）', () => {
    expect(guard('G2').run(SRC)).toBe('')
  })
  it('c. 纯函数传 leaves 时请假数=leaves.length（G4 原意）', () => {
    const derive = deriveFn(SRC)
    expect(derive).toBeTypeOf('function')
    const rows = [{ id: 'a', personName: '张三', date: '2026-11-01', status: 'normal' }]
    expect(derive?.(rows, [{ id: 'l1' }, { id: 'l2' }, { id: 'l3' }]).find((s) => s.label === '请假')?.value).toBe(3)
    expect(derive?.(rows, []).find((s) => s.label === '请假')?.value).toBe(0)
  })
  it('d. 区间跨月只计一次（G3）', () => {
    expect(guard('G3').run(SRC)).toBe('')
  })
  it('e. 无请假且无 status=3 时为 0（G4 原意）', () => {
    const derive = deriveFn(SRC)
    expect(derive?.([{ id: 'a', personName: '张三', date: '2026-11-01', status: 'normal' }], []).find((s) => s.label === '请假')?.value).toBe(0)
  })
  it('f. 统计调用消费当月请假行（G5）', () => {
    expect(guard('G5').run(SRC)).toBe('')
  })
  it('g. 四卡顺序与 status=3 兼容口径（G4）', () => {
    expect(guard('G4').run(SRC)).toBe('')
  })
})
