// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t50 / R13 行为级契约：attendance.vue 模板从平铺重组为
 * 「今日打卡 → 月度概览 → 考勤明细」三个 role=region 分区叙事。
 * 锚点切片 + 分区归属 + 交互真消费 + 字段按名读取 + script 逐字零改。
 * 删分区/交互旁路/位置拆分/script 篡改即变红；一屏回答「今天怎么打卡/月度如何/明细是什么」。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
import { statusLabel } from '../../services/statusLabels'

const P = readFileSync(resolve(import.meta.dirname, './attendance.vue'), 'utf8')
const A_OPEN = '<view class="today-section" role="region" aria-label="今日打卡">'
const B_OPEN = '<view class="overview-section" role="region" aria-label="月度概览"'
const C_OPEN = '<view class="details-section" role="region" aria-label="考勤明细"'

function between(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  const b = source.indexOf(end, a + 1)
  expect(a, 'missing start anchor: ' + start).toBeGreaterThanOrEqual(0)
  expect(b, 'missing end anchor: ' + end).toBeGreaterThan(a)
  return source.slice(a, b)
}

describe('t50 R13 考勤页三分区契约', () => {
  const script = P.slice(0, P.indexOf('<template>'))
  const today = between(P, A_OPEN, B_OPEN)
  const overview = between(P, B_OPEN, C_OPEN)
  const details = P.slice(P.indexOf(C_OPEN), P.lastIndexOf('</template>'))

  it('① 三分区语义锚点存在且顺序 今日打卡 → 月度概览 → 考勤明细', () => {
    const a = P.indexOf(A_OPEN)
    const b = P.indexOf(B_OPEN)
    const c = P.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(today).toContain('aria-label="今日打卡"')
    expect(overview).toContain('aria-label="月度概览"')
    expect(details).toContain('aria-label="考勤明细"')
    expect(P).toContain('role="region"')
  })

  it('② 今日打卡区真消费打卡交互与状态，非死按钮', () => {
    expect(today).toContain("{{ pre?.date || '今日' }}")
    expect(today).toContain("{{ pre?.group?.groupName || '未加入考勤组' }}")
    expect(today).toContain('@tap="doCheck(\'checkIn\')"')
    expect(today).toContain('@tap="doCheck(\'checkOut\')"')
    expect(today).toContain('@tap="doCheckFromOut(\'checkIn\')"')
    expect(today).toContain(':disabled="checking || !pre?.canCheckIn"')
    expect(today).toContain('{{ preError }}')
    expect(today).toContain('labelOf(r.checkInType)')
    expect(today).toContain('fmtTime(r.createTime)')
    expect(today).toContain('class="o2-cta-btn"')
    expect(today).toContain('@tap="applyLeave"')
  })

  it('③ 月度概览区真消费 statText 与错误态重试，禁位置拆分', () => {
    expect(overview).toContain('{{ statText() }}')
    expect(overview).toContain('{{ mineError }}')
    expect(overview).toMatch(/@tap="loadMine\(\)"/)
    expect(overview).toContain('v-if="apiVersion"')
    expect(overview).not.toContain(".split(' · ')")
    expect(overview).not.toContain('parts[0]')
  })

  it('④ 考勤明细区按名取值 d.date/d.status，加载骨架+空态非死控件', () => {
    expect(details).toContain('v-if="myLoading"')
    expect(details).toContain('ai-skeleton-list')
    expect(details).toContain('v-else-if="myDetails.length === 0"')
    expect(details).toContain('暂无考勤明细')
    expect(details).toContain('v-for="d in myDetails"')
    expect(details).toContain("{{ d.date || '—' }}")
    expect(details).toContain("{{ statusLabel(d.status) || '正常' }}")
    expect(details).not.toContain(".split(' · ')")
    expect(details).not.toContain('parts[')
  })

  it('④b 反证：明细状态必须经 statusLabel 中文化，直出英文原值即变红', () => {
    // 模板回退成 {{ d.status || '正常' }}（英文原值直出）时，负向断言立即失败。
    expect(details).not.toMatch(/\{\{\s*d\.status\s*\|\|/)
    // statusLabel 若退化为原样返回，中文正向断言与 not.toBe 同时失败。
    expect(statusLabel('normal')).toBe('正常')
    expect(statusLabel('normal')).not.toBe('normal')
  })

  it('⑤ script 逐字零改：statText/loadMineSeq/调用链/fmtTime/labelOf 核心锚点保留', () => {
    expect(script).toContain('const detail = s.detailByStatus')
    expect(script).toContain('agg.recognized')
    expect(script).toContain("pick('normalCount') || pick('normal') || '0'")
    expect(script).toContain('const seq = ++loadMineSeq')
    expect(script).toContain('await Promise.allSettled')
    expect(script).toContain('if (seq !== loadMineSeq) return')
    expect(script).toContain('myDetails.value = toMyDetailRows(detailResp.value.data)')
    expect(script).toContain("describeLoadError('月度考勤加载失败', failed.reason)")
    expect(script).toContain('const d = parseServerDate(value)')
    expect(script).toContain("if (t.includes('out')")
    expect(script).toContain('attendanceApi.check(kind)')
    expect(script).toContain('attendanceApi.selfHolidayApply({ holidayDate: leaveDate.value, reason: leaveReason.value })')
  })

  it('⑥ 守卫零破坏：骨架数≥2、statText 字面量、品牌锚点、无硬编码色', () => {
    expect((P.match(/ai-skeleton-list/g) ?? []).length).toBeGreaterThanOrEqual(2)
    expect(P).toContain('{{ statText() }}')
    expect(P).toMatch(/class="[^"]*\bai-[a-z-]+\b[^"]*"/)
    expect(P).not.toMatch(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/)
  })
})
