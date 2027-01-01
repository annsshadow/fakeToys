// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, './attendance.vue'), 'utf8')
function bodyOf(signature: string): string {
  const start = src.indexOf(signature)
  if (start < 0) throw new Error('未找到 ' + signature)
  const open = src.indexOf('{', start)
  let depth = 0
  for (let i = open; i < src.length; i++) {
    if (src[i] === '{') depth++
    else if (src[i] === '}') { depth--; if (depth === 0) return src.slice(open + 1, i) }
  }
  throw new Error('未闭合 ' + signature)
}
const Fn = Object.getPrototypeOf(() => {}).constructor

describe('移动考勤回归：issue-624 / issue-628', () => {
  it('issue-628：applyLeave 拒绝 2 月 30 日、非闰年 2 月 29 日和文字，保留事由不提交', async () => {
    const body = bodyOf('async function applyLeave(): Promise<void>').split(': Promise<void>').join('')
    const toasts: string[] = []
    const calls: any[] = []
    const uni = { showToast: (o: any) => toasts.push(String(o.title)) }
    const attendanceApi = { selfHolidayApply: async (payload: any) => { calls.push(payload) } }
    const run = async (date: string) => {
      calls.length = 0
      toasts.length = 0
      const leaveDate = { value: date }
      const leaveReason = { value: '事由保留' }
      const leaveBusy = { value: false }
      const AsyncFn = Object.getPrototypeOf(async () => {}).constructor;
      const fn = new AsyncFn('uni', 'attendanceApi', 'leaveDate', 'leaveReason', 'leaveBusy', body)
      await fn(uni, attendanceApi, leaveDate, leaveReason, leaveBusy)
      return { calls: [...calls], toasts: [...toasts], leaveReason: leaveReason.value }
    }
    for (const bad of ['2026-02-30', '2026-02-29', '随便文字']) {
      const r = await run(bad)
      expect(r.calls, bad).toHaveLength(0)
      expect(r.toasts.join('|'), bad).toContain('有效日期')
      expect(r.leaveReason).toBe('事由保留')
    }
    expect((await run('2028-02-29')).calls).toEqual([{ holidayDate: '2028-02-29', reason: '事由保留' }])
    expect((await run('2026-10-09')).calls).toEqual([{ holidayDate: '2026-10-09', reason: '事由保留' }])
  });

  it('issue-624：默认月统计显式传 UTC+8 业务年月，与打卡日期同口径', () => {
    const load = bodyOf('async function loadMine(): Promise<void>')
    expect(load).toMatch(/new Date\(Date\.now\(\) \+ 8 \* 60 \* 60 \* 1000\)/)
    expect(load).toMatch(/attendanceApi\.myStatistic\(statPayload\)/)
    // 北京时间 2027-01-01 00:30 = UTC 2026-12-31 16:30，平移 +8h 后取 UTC 字段。
    const now = Date.UTC(2026, 11, 31, 16, 30)
    const shifted = new Date(now + 8 * 60 * 60 * 1000)
    expect(String(shifted.getUTCFullYear())).toBe('2027')
    expect(String(shifted.getUTCMonth() + 1).padStart(2, '0')).toBe('01')
  });
});
