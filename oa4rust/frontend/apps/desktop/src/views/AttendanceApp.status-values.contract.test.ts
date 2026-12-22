// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R650 RED→GREEN：考勤状态列与统计卡兼容后端权威英文值域 normal/late/init/nonesign，保留数字串1/2/3兼容。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(__dirname, './AttendanceApp.vue'), 'utf8')
const tagStart = source.indexOf('<script setup')
const scriptOpen = source.indexOf('>', tagStart)
const scriptClose = source.indexOf('<' + '/' + 'script>', scriptOpen)
const script = scriptClose > scriptOpen ? source.slice(scriptOpen + 1, scriptClose) : ''
const js = ts.transpileModule(script, {
  compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.ESNext },
}).outputText

function extractFn(name: string): string {
  const i = js.indexOf(`function ${name}(`)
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

const statusTxtSrc = extractFn('statusTxt')
const statusClassSrc = extractFn('statusClass')
const deriveSrc = extractFn('deriveAttendanceStats')
const statusTxt = statusTxtSrc ? (new Function(`${statusTxtSrc}; return statusTxt;`)() as (s?: string) => string) : null
const statusClass = statusClassSrc
  ? (new Function(`${statusClassSrc}; return statusClass;`)() as (s?: string) => string)
  : null
const derive = deriveSrc
  ? (new Function(`${deriveSrc}; return deriveAttendanceStats;`)() as (
      rows: any[],
    ) => Array<{ label: string; value: number }>)
  : null
const val = (rows: any[], label: string) => derive?.(rows).find((s) => s.label === label)?.value

const backendRow = (id: string, status: string, day: string) => ({ id, personId: 'p1', date: day, status })

describe('R650 考勤状态英文值域兼容契约', () => {
  it('三函数可被真实执行', () => {
    expect(statusTxt).toBeTypeOf('function')
    expect(statusClass).toBeTypeOf('function')
    expect(derive).toBeTypeOf('function')
  })

  it('statusTxt 对后端英文值域返正确文案且非破折号', () => {
    expect(statusTxt?.('normal')).toBe('正常')
    expect(statusTxt?.('late')).toBe('迟到')
    expect(statusTxt?.('init')).toBe('初始化')
    expect(statusTxt?.('nonesign')).toBe('未签到')
  })

  it('statusClass 对英文值域返已存在 CSS 类', () => {
    expect(statusClass?.('normal')).toBe('normal')
    expect(statusClass?.('late')).toBe('late')
    expect(statusClass?.('init')).toBe('pending')
    expect(statusClass?.('nonesign')).toBe('pending')
    // t738：保留样式守卫（CSS 类定义没有可观测运行时行为，且真挂载 AttendanceApp 需整套
    // sdk/vue-query/session harness），但改为格式无关正则：容忍空白/选择器组合写法。
    for (const cls of ['normal', 'late', 'pending']) {
      expect(source, '缺少样式 .badge.' + cls).toMatch(new RegExp(`\\.badge\\.${cls}\\b`))
    }
  })

  it('数字串1/2兼容保留', () => {
    expect(statusTxt?.('1')).toBe('正常')
    expect(statusTxt?.('2')).toBe('迟到')
    expect(statusClass?.('1')).toBe('normal')
    expect(statusClass?.('2')).toBe('late')
  })

  it('后端四键形状无checkInTime时 normal/late计入实际/迟到，统计不再恒0', () => {
    const rows = [
      backendRow('a', 'normal', '2026-11-01'),
      backendRow('b', 'late', '2026-11-02'),
      backendRow('c', 'init', '2026-11-03'),
    ]
    expect(val(rows, '应出勤')).toBe(3)
    expect(val(rows, '实际出勤')).toBe(2)
    expect(val(rows, '迟到')).toBe(1)
    expect(rows[0]).not.toHaveProperty('checkInTime')
  })

  it('leave仅认数字3，不臆造英文串到请假', () => {
    expect(val([backendRow('c', '3', '2026-11-01')], '请假')).toBe(1)
    expect(val([backendRow('c', 'init', '2026-11-01')], '请假')).toBe(0)
    expect(val([backendRow('c', 'nonesign', '2026-11-01')], '请假')).toBe(0)
    expect(val([backendRow('c', 'normal', '2026-11-01')], '请假')).toBe(0)
    expect(val([backendRow('c', 'late', '2026-11-01')], '请假')).toBe(0)
  })

  it('传入 leaves 时优先按真实请假行计数', () => {
    const rows = [backendRow('c', 'normal', '2026-11-01')]
    expect((derive as any)?.(rows, [{ id: 'l1' }, { id: 'l2' }]).find((s: any) => s.label === '请假')?.value).toBe(2)
    expect(val(rows, '请假')).toBe(0)
  })

  it('未知值回退破折号/空串', () => {
    expect(statusTxt?.('weird')).toBe('—')
    expect(statusTxt?.(undefined)).toBe('—')
    expect(statusClass?.('weird')).toBe('')
    expect(statusClass?.(undefined)).toBe('')
  })
})
