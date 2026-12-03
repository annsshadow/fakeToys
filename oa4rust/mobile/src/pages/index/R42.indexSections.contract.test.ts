// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './index.vue')
const SRC = readFileSync(P, 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')
const STRICT = true // R92 双向反证开关：false 时跳过真行为断言

// R42 BASE（改造前 HEAD==WT，script/style 逐字零改）
const HEAD_SCRIPT = 'a3aef1c3ba7443ba788f79e3a769ba90bdbccd6fe0944440f94de4d5f4ac80f6'
const HEAD_STYLE = 'c8a19b6972e23cf5adbe4d248e9042eb27adbb704bffcff0bc015ea748309251'

const A_OPEN = '<view class="index-section" role="region" aria-label="个人概览">'
const B_OPEN = '<view class="index-section" role="region" aria-label="今日焦点">'
const C_OPEN = '<view class="index-section" role="region" aria-label="公告与动态">'
const TPL_END = '</template>'

function between(start: string, end: string): string {
  const a = SRC.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = SRC.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return SRC.slice(a + start.length, b)
}

const overviewSlice = between(A_OPEN, B_OPEN)
const focusSlice = between(B_OPEN, C_OPEN)
const noticeSlice = between(C_OPEN, TPL_END)
const SCRIPT = SRC.slice(0, SRC.indexOf('<template>'))
const STYLE = SRC.slice(SRC.indexOf('<style scoped>'))

describe('R42 index.vue 首页三分区 IA 契约', () => {
  it('①三分区 role=region 顺序与切片归属', () => {
    expect((SRC.match(/role="region"/g) ?? []).length).toBe(3)
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(SRC.match(/aria-label="个人概览"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="今日焦点"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="公告与动态"/g)?.length ?? 0).toBe(1)
    expect(overviewSlice).toContain('class="hero o2-page-head"')
    expect(overviewSlice).toContain('displayName()')
    expect(overviewSlice).toContain('class="o2-stat-strip"')
    expect(overviewSlice).toContain('pendingBadgeText')
    expect(overviewSlice).toContain('todayRecords')
    expect(overviewSlice).not.toContain('class="focus-bento')
    expect(focusSlice).toContain('class="focus-bento today-focus"')
    expect(focusSlice).toContain('todayFocus.pending')
    expect(focusSlice).toContain('todayFocus.attendance')
    expect(focusSlice).toContain('todayFocus.notice')
    expect(focusSlice).toContain('noticePreview')
    expect(focusSlice).not.toContain('class="section-card"')
    expect(noticeSlice).toContain('class="section-card"')
    expect(noticeSlice).toContain('notices.length === 0 && noticesError')
    expect(noticeSlice).toContain('class="section-head"')
    expect(noticeSlice).toContain('class="grid"')
    expect(noticeSlice).toContain('class="notice-mask"')
    expect(noticeSlice).not.toContain('class="focus-bento')
  })

  it('②三分区顶层开标签严格相邻 b=a+1/c=b+1，禁 spacer 插空', () => {
    const lines = SRC.split('\n')
    const openings = lines.filter((l) => /^ {4}<view\b/.test(l))
    expect(openings.length).toBe(3)
    const a = openings.findIndex((l) => l.includes('aria-label="个人概览"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(openings[a + 1], 'B 未紧随 A').toContain('aria-label="今日焦点"')
    expect(openings[a + 2], 'C 未紧随 B').toContain('aria-label="公告与动态"')
  })

  it('③C 区公告四态链 error/empty/banner/list 完整相邻不得拆散', () => {
    const opens = noticeSlice.split('\n').filter((l) => /^ {8}<view\b/.test(l))
    const i = opens.findIndex((l) => l.includes('v-if="notices.length === 0 && noticesError"'))
    expect(i, '缺 error 态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'empty 态未紧随 error').toContain('v-else-if="notices.length === 0"')
    expect(opens[i + 2], 'banner 未紧随 empty').toContain('v-if="noticesError && notices.length > 0"')
    expect(opens[i + 3], 'list 未紧随 banner').toContain('v-for="n in notices"')
  })

  it('④真消费无死控件，字段按名取值禁位置拆分', () => {
    const acts = [
      '@tap="quickActionsOpen = true"',
      '@tap="goTab(\'/pages/process/process\')"',
      '@tap="goPage(\'/pages/process/start\')"',
      '@tap="viewNotice = n"',
      '@tap="loadNotices(true)"',
      '@tap="viewNotice = null"',
      '@tap.stop',
      '@select="onQuickActionSelect"',
    ]
    for (const t of acts) expect(SRC, t).toContain(t)
    expect((SRC.match(/@tap="viewNotice = n"/g) ?? []).length).toBe(2)
    const tpl = SRC.slice(SRC.indexOf('<template>'), SRC.indexOf('</template>'))
    expect(tpl).not.toContain('href="#"')
    expect(SRC).not.toContain('.split(\' · \')')
    expect(tpl).not.toMatch(/\[[01]\]/)
    expect(overviewSlice).toContain('pendingOverflow')
    expect(focusSlice).toContain('noticePreview.length === 0')
    expect(noticeSlice).toContain('(n.createTime || \'\').slice(0, 10)')
  })

  it('⑤script/style 逐字零改与业务守卫锚点保留', () => {
    expect(sha256(SCRIPT)).toBe(HEAD_SCRIPT)
    expect(sha256(STYLE)).toBe(HEAD_STYLE)
    expect(SCRIPT).toContain('const todayFocus = computed')
    expect(SCRIPT).toContain('const noticePreview = computed')
    expect(SCRIPT).toContain('async function loadNotices')
    expect(SCRIPT).toContain('function goTab(url: string)')
    expect(SCRIPT).toContain('function onQuickActionSelect')
    expect(SCRIPT).not.toContain('role="region"')
    expect(STYLE).not.toContain('role="region"')
    expect(STYLE).not.toContain('@tap')
  })

  it('⑥守卫视觉/键盘可达锚点保留、职责边界清晰', () => {
    expect(SRC).toContain('<view class="page ai-surface-gradient">')
    expect(overviewSlice).toContain('stat-card ai-brand-fill ai-pressable')
    expect(overviewSlice).toContain('aria-label="打开快捷操作"')
    expect(SRC.match(/class="cell ai-pressable"/g)?.length ?? 0).toBe(12)
    expect(SRC.match(/class="retry-btn"/g)?.length ?? 0).toBe(2)
    expect(SRC).toContain('class="notice o2-list-item"')
    expect(SRC).toContain('role="alert"')
    expect(SRC).toContain('role="button"')
    expect(SRC.match(/@keydown\.enter=/g)?.length ?? 0).toBeGreaterThanOrEqual(17)
    expect(SRC).not.toContain('href="#"')
    expect(overviewSlice).not.toContain('class="section-card"')
    expect(focusSlice).not.toContain('class="grid"')
  })

  // R92 今日出勤口径错配：statistics→preCheck 真行为契约（test-first 红线）
  it('⑦今日出勤取 preCheck 今日本人 3 条，非 statistics 全公司 99 条', async () => {
    if (!STRICT) return
    expect(SRC).toContain('async function loadTodayAttendance()')
    const body = (SRC.match(/async function loadTodayAttendance\(\)\s*\{([\s\S]*?)\n\}/) ?? [])[1]
    expect(body, 'loadTodayAttendance 函数体须可定位').toBeTruthy()
    const attendanceApi = {
      statistics: async () => ({ data: [{ date: '2026-12-03', records: 99, status: 'ok' }] }),
      preCheck: async () => ({ data: { date: '2026-12-03', records: [{ id: 'r1' }, { id: 'r2' }, { id: 'r3' }] } }),
    }
    const todayRecords = { value: null as number | null }
    const runLoad = new Function('attendanceApi', 'todayRecords', 'return (async () => {\n' + body + '\n})()')
    await runLoad(attendanceApi, todayRecords)
    expect(todayRecords.value, '须取 preCheck 今日本人 3 条，非 statistics 全公司 99 条').toBe(3)
  })
})
