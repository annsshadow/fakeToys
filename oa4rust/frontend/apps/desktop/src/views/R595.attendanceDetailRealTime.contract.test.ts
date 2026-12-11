// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R595（t209）：考勤明细三列必须展示后端真实打卡时间与工时（工时带中文单位），说明行不得再说「本页暂不提供」，
// 月份切换必须回到第 1 页，总数取信封 count 而不是当前页长度。反证对真实源文件做变异后实跑判红。
// @vitest-environment node

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(fileURLToPath(new URL('./AttendanceApp.vue', import.meta.url)), 'utf8')

function extractFn(src: string, name: string): string {
  const i = src.indexOf('function ' + name + '(')
  if (i < 0) return ''
  const end = src.indexOf('\n}\n', i)
  return end < 0 ? '' : src.slice(i, end + 2)
}

function runWorkHours(src: string, value: unknown): string {
  const body = extractFn(src, 'workHoursText')
    .replace('value?: number | null', 'value')
    .replace('): string {', ') {')
  if (!body) throw new Error('缺少 workHoursText')
  const fn = new Function(body + '\nreturn workHoursText;')() as (v: unknown) => string
  return fn(value)
}

function runMonthChange(src: string): { page: number; loads: number } {
  const body = extractFn(src, 'onMonthChange')
  if (!body) throw new Error('缺少 onMonthChange')
  const page = { value: 2 }
  let loads = 0
  const fn = new Function('page', 'loadData', body + '\nreturn onMonthChange;')(page, () => { loads += 1 }) as () => void
  fn()
  return { page: page.value, loads }
}

function unpackBlock(src: string): string {
  const anchor = src.indexOf('attendancedetail/filter/list?month=')
  if (anchor < 0) return ''
  const thenAt = src.indexOf('.then((r: any) => {', anchor)
  if (thenAt < 0) return ''
  const blockStart = src.indexOf('\n', thenAt) + 1
  const clampComment = src.indexOf('// 切换月份', blockStart)
  if (clampComment < blockStart) return ''
  return src.slice(blockStart, clampComment)
}

function runUnpack(src: string, resp: unknown): number {
  const block = unpackBlock(src)
  if (!block) throw new Error('未找到明细解包块')
  const fn = new Function('r', 'records', 'totalPages', block + '\nreturn totalPages.value;') as (r: unknown, rec: { value: unknown[] }, tp: { value: number }) => number
  return fn(resp, { value: [] }, { value: 0 })
}

type Guard = { id: string; run: (src: string) => string }

const GUARDS: Guard[] = [
  {
    id: 'G1',
    run: (src) => {
      const line = src.split('\n').find((l) => l.includes('attendance-detail-source-note')) ?? ''
      if (!line) return '说明行缺失'
      if (!line.includes('打卡记录')) return '说明行未说明数据来自打卡记录'
      if (line.includes('暂不提供')) return '说明行仍含「暂不提供」'
      if (line.includes('不提供')) return '说明行仍含与事实相反的「不提供」措辞'
      return ''
    },
  },
  {
    id: 'G2',
    run: (src) => {
      const faked = src.match(/r\.(?:checkInTime|checkOutTime)\|\|'(?!—)([^']+)'/)
      if (faked) return '列出现伪造值：' + faked[1]
      const cells = ["{{r.checkInTime||'—'}}", "{{r.checkOutTime||'—'}}", '{{workHoursText(r.workHours)}}']
      for (const cell of cells) if (!src.includes(cell)) return '列未渲染真实键：' + cell
      if (/r\.workHours\s*[+\-*/]/.test(src)) return '工时被前端推算'
      const section = src.slice(src.indexOf('role="table"'), src.indexOf('attendance-detail-source-note'))
      for (const bad of ["'09:00'", "'18:00'", "'00:00'"]) if (section.includes(bad)) return '明细区出现默认时间：' + bad
      return ''
    },
  },
  {
    id: 'G3',
    run: (src) => {
      if (runWorkHours(src, 483) !== '483 分钟') return '工时未带中文单位：' + runWorkHours(src, 483)
      if (runWorkHours(src, null) !== '—') return '工时 null 未用「—」占位'
      if (runWorkHours(src, undefined) !== '—') return '工时 undefined 未用「—」占位'
      if (runWorkHours(src, 0) !== '0 分钟') return '零工时被吞：' + runWorkHours(src, 0)
      return ''
    },
  },
  {
    id: 'G4',
    run: (src) => {
      const out = runMonthChange(src)
      if (out.page !== 1) return '切月份未把 page 重置为 1：page=' + out.page
      if (out.loads !== 1) return '切月份未触发重新拉取：' + out.loads
      return ''
    },
  },
  {
    id: 'G5',
    run: (src) => {
      const pages = runUnpack(src, { data: [{ id: 'a' }], count: 45, type: 'success' })
      if (pages !== 3) return '总数未取信封 count：totalPages=' + pages
      return ''
    },
  },
  {
    id: 'G6',
    run: (src) => {
      const tpl = src.slice(0, src.indexOf('<script'))
      if (!tpl.includes('data-testid="attendance-detail-total"')) return '缺少总条数展示'
      if (!tpl.includes('{{totalCount}}')) return '总条数展示未使用 totalCount'
      if (!src.includes('totalCount.value = total')) return '总数未写入 totalCount'
      if (!/const stats = computed\(\(\) => deriveAttendanceStats\(records\.value,\s*leaveRowsForMonth\.value\)\)/.test(src)) return '指标卡未由当月明细派生'
      return ''
    },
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

function replaceOnce(src: string, from: string, to: string): string {
  if (!src.includes(from)) throw new Error('变异锚点不存在：' + from)
  return src.replace(from, to)
}

describe('R595 考勤明细真实打卡时间与工时', () => {
  it('基线：全部守卫通过', () => {
    expect(failuresOf(SRC)).toEqual([])
  })
  it('① 说明行如实说明来自当天打卡记录，不再说「暂不提供」', () => {
    expect(guard('G1').run(SRC)).toBe('')
  })
  it('② 三列渲染真实键且没有伪造时间或前端推算', () => {
    expect(guard('G2').run(SRC)).toBe('')
  })
  it('③ 工时带中文单位，无值占位「—」，零值不被吞', () => {
    expect(guard('G3').run(SRC)).toBe('')
  })
  it('④ 切月份回到第 1 页并重新拉取', () => {
    expect(guard('G4').run(SRC)).toBe('')
  })
  it('⑤ 总数取信封 count 而不是当前页长度', () => {
    expect(guard('G5').run(SRC)).toBe('')
  })
  it('⑥ 总条数展示与指标卡同源于当月筛选结果', () => {
    expect(guard('G6').run(SRC)).toBe('')
  })
})

describe('R595 反证：变异必须判红', () => {
  it('① 说明行改回「本页暂不提供」→ 判红', () => {
    const mutated = replaceOnce(SRC, '没有打卡记录时显示「—」', '本页暂不提供。')
    expect(failuresOf(mutated)).toEqual(['说明行仍含「暂不提供」'])
  })
  it('② 上班列加 09:00 兜底 → 判红', () => {
    const mutated = replaceOnce(SRC, "{{r.checkInTime||'—'}}", "{{r.checkInTime||'09:00'}}")
    expect(failuresOf(mutated)).toEqual(['列出现伪造值：09:00'])
  })
  it('③ 切月份不重置 page → 判红', () => {
    const mutated = replaceOnce(SRC, '  page.value = 1\n', '')
    expect(failuresOf(mutated)).toEqual(['切月份未把 page 重置为 1：page=2'])
  })
  it('④ 用当前页长度当总数 → 判红', () => {
    const mutated = replaceOnce(SRC, 'r?.count ?? list.length', 'list.length')
    expect(failuresOf(mutated)).toEqual(['总数未取信封 count：totalPages=1'])
  })
})
