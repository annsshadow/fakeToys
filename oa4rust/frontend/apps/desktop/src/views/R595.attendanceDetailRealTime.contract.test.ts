// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// R595（t209）：考勤明细三列必须展示后端真实打卡时间与工时（工时带中文单位），说明行不得再说「本页暂不提供」，
// 月份切换必须回到第 1 页，总数取信封 count 而不是当前页长度。
// 收口（t812）：G3/G4/G5 为源码函数体提取执行（调用级行为断言）；G1 语义关键词守卫；
// G2/G6 的模板接线断言改为容忍空白/引号的正则，避免脆弱 needle；内置变异元测试删除，
// 反证改为外部注入（改源文件实跑判红 + SHA256 还原）。详见 note 144。
// @vitest-environment node

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'
import { unwrapPage } from '../utils/pageEnvelope'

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

/** 取出包含指定文本的顶层函数体（用于从真实源码执行查询回调）。 */
/** 取出包含指定文本的 useQuery queryFn 函数体（调用级行为断言）。 */
function extractFunctionBody(src: string, marker: string): string {
  const at = src.indexOf(marker)
  if (at < 0) return ''
  const qf = 'queryFn: async () => {'
  const qfAt = src.lastIndexOf(qf, at)
  if (qfAt < 0) return ''
  const brace = qfAt + qf.length - 1
  let depth = 0
  let quote = ''
  for (let i = brace; i < src.length; i++) {
    const c = src[i]!
    if (quote) {
      if (c === '\\') { i++; continue }
      if (c === quote) quote = ''
      continue
    }
    if (c === "'" || c === '"' || c === '`') { quote = c; continue }
    if (c === '{') depth++
    else if (c === '}') { depth--; if (depth === 0) return src.slice(brace + 1, i) }
  }
  return ''
}

function runUnpack(src: string, resp: unknown): number {
  // 明细查询现为 useQuery({ queryFn: async () => { ... } })，抽取真实源码块，
  // 去掉 await / TS 标注后同步执行，验证 totalPages 来自信封 count。
  const block = extractFunctionBody(src, 'attendanceService.listDetails(month.value, page.value)')
    .replace(/\bawait\s+/g, '')
    .replace(/:\s*any/g, '')
    .replace(/unwrapPage<[^>]+>/g, 'unwrapPage')
  if (!block) throw new Error('未找到明细解包块')
  const attendanceService = {
    listDetails: () => resp,
  }
  const records = { value: [] as unknown[] }
  const totalPages = { value: 0 }
  const totalCount = { value: 0 }
  const recsError = { value: '' }
  const page = { value: 1 }
  const fn = new Function(
    'month', 'monthValue', 'page', 'records', 'totalPages', 'totalCount', 'recsError', 'attendanceService', 'clampPage', 'describeListError', 'unwrapPage',
    block,
  ) as (...args: unknown[]) => void
  fn(
    { value: '2026-12' }, '2026-12', page, records, totalPages, totalCount, recsError,
    attendanceService, (v: number, max: number) => Math.min(Math.max(1, v), max), () => 'err', unwrapPage,
  )
  return totalPages.value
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
      // 模板插值断言改为容忍空白/引号的正则（旧 needle 会因格式变化误报）
      const cells = [
        /\{\{\s*r\.checkInTime\s*\|\|\s*['"]—['"]\s*\}\}/,
        /\{\{\s*r\.checkOutTime\s*\|\|\s*['"]—['"]\s*\}\}/,
        /\{\{\s*workHoursText\(\s*r\.workHours\s*\)\s*\}\}/,
      ]
      for (const cell of cells) if (!cell.test(src)) return '列未渲染真实键：' + cell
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
      // 模板接线断言改为容忍空白/引号的正则（旧 needle 会对格式变化误报）
      if (!/data-testid\s*=\s*["']attendance-detail-total["']/.test(tpl)) return '缺少总条数展示'
      if (!/\{\{\s*totalCount\s*\}\}/.test(tpl)) return '总条数展示未使用 totalCount'
      if (!/totalCount\.value\s*=\s*total\b/.test(src)) return '总数未写入 totalCount'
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
