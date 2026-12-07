// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './calendar.vue')
const SRC = readFileSync(P, 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

// R44 BASE（改造前 HEAD==WT，script/style 逐字零改）
const HEAD_SCRIPT = 'f2864238b51851a1233a7d13bb6a730d94764af27b82f1cb8a26d71aded298ef'
const HEAD_STYLE = 'ded92c8fcc3812d72af82d2c1fb8fc5ae09a2989acead79974fa840614c3acba'

const A_OPEN = '<view class="calendar-section" role="region" aria-label="日历与事件操作">'
const B_OPEN = '<view class="calendar-section" role="region" aria-label="日程列表">'
const C_OPEN = '<view class="calendar-section" role="region" aria-label="日程详情">'
const TPL_END = '</template>'

function between(start: string, end: string): string {
  const a = SRC.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = SRC.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return SRC.slice(a + start.length, b)
}

const opsSlice = between(A_OPEN, B_OPEN)
const listSlice = between(B_OPEN, C_OPEN)
const detailSlice = between(C_OPEN, TPL_END)
const SCRIPT = SRC.slice(0, SRC.indexOf('<template>'))
const STYLE = SRC.slice(SRC.indexOf('<style scoped>'))
const TPL = SRC.slice(SRC.indexOf('<template>'), SRC.indexOf('</template>'))

describe('R44 calendar.vue 日历页三分区 IA 契约', () => {
  it('①三分区 role=region 顺序与切片归属', () => {
    expect((SRC.match(/role="region"/g) ?? []).length).toBe(3)
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(SRC.match(/aria-label="日历与事件操作"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="日程列表"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="日程详情"/g)?.length ?? 0).toBe(1)
    expect(opsSlice).toContain('class="tabs ai-brand-fill"')
    expect(opsSlice).toContain('@tap="switchRange(r.key)"')
    expect(opsSlice).toContain('class="sub-row"')
    expect(opsSlice).toContain('v-if="showCalendarForm"')
    expect(opsSlice).toContain('v-if="composing"')
    expect(opsSlice).toContain('@tap="submitCalendar"')
    expect(opsSlice).toContain('@tap="submitEvent"')
    expect(opsSlice).not.toContain('v-if="detailLoading"')
    expect(listSlice).toContain("v-if=\"eventsView === 'loading'\"")
    expect(listSlice).toContain("v-else-if=\"eventsView === 'error'\"")
    expect(listSlice).toContain("v-else-if=\"eventsView === 'empty'\"")
    expect(listSlice).toContain('v-for="e in events"')
    expect(listSlice).toContain('error-banner')
    expect(listSlice).not.toContain('class="tabs ai-brand-fill"')
    expect(listSlice).not.toContain('class="card detail"')
    expect(detailSlice).toContain('v-if="detailLoading"')
    expect(detailSlice).toContain('v-else-if="detail"')
    expect(detailSlice).toContain('@tap="detail = null"')
    expect(detailSlice).toContain('@tap="removeEvent(detail)"')
    expect(detailSlice).not.toContain('v-for="e in events"')
    expect(detailSlice).not.toContain('class="tabs ai-brand-fill"')
  })

  it('②三分区顶层开标签严格相邻 b=a+1/c=b+1，禁 spacer 插空', () => {
    const openings = SRC.split('\n').filter((l) => /^ {4}<view\b/.test(l))
    expect(openings.length).toBe(3)
    const a = openings.findIndex((l) => l.includes('aria-label="日历与事件操作"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(openings[a + 1], 'B 未紧随 A').toContain('aria-label="日程列表"')
    expect(openings[a + 2], 'C 未紧随 B').toContain('aria-label="日程详情"')
  })

  it('③B 区四态链 loading-error-empty + error-banner + list 完整相邻不得拆散', () => {
    const opens = listSlice.split('\n').filter((l) => /^ {6}<view\b/.test(l))
    const i = opens.findIndex((l) => l.includes("v-if=\"eventsView === 'loading'\""))
    expect(i, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'error 态未紧随 loading').toContain("v-else-if=\"eventsView === 'error'\"")
    expect(opens[i + 2], 'empty 态未紧随 error').toContain("v-else-if=\"eventsView === 'empty'\"")
    expect(opens[i + 3], 'error-banner 未紧随 empty').toContain('error-banner')
    expect(opens[i + 4], 'list 未紧随 error-banner').toContain('v-for="e in events"')
  })

  it('④真消费无死控件：交互 handler 归属分正确、计数正确，删绑定必转红', () => {
    const acts = [
      '@tap="switchRange(r.key)"',
      '@tap="toggleCalendarForm"',
      '@tap="toggleCompose"',
      '@tap="submitCalendar"',
      '@tap="submitEvent"',
      '@tap="openEvent(e)"',
      '@tap="load()"',
      '@tap="detail = null"',
      '@tap="removeEvent(detail)"',
    ]
    for (const t of acts) expect(SRC, t).toContain(t)
    expect((SRC.match(/@tap="load\(\)"/g) ?? []).length).toBe(2)
    expect((SRC.match(/@tap="openEvent\(e\)"/g) ?? []).length).toBe(1)
    expect((SRC.match(/@tap="removeEvent\(detail\)"/g) ?? []).length).toBe(1)
    expect((SRC.match(/@tap="detail = null"/g) ?? []).length).toBe(1)
    for (const t of ['@tap="switchRange(r.key)"', '@tap="toggleCalendarForm"', '@tap="toggleCompose"', '@tap="submitCalendar"', '@tap="submitEvent"']) {
      expect(opsSlice, t).toContain(t)
    }
    expect(listSlice).toContain('@tap="openEvent(e)"')
    expect((listSlice.match(/@tap="load\(\)"/g) ?? []).length).toBe(2)
    expect(detailSlice).toContain('@tap="detail = null"')
    expect(detailSlice).toContain('@tap="removeEvent(detail)"')
    expect(TPL).not.toContain('href="#"')
    expect(TPL).not.toMatch(/\[[01]\]/)
  })

  it('⑤script/style 逐字零改与业务守卫锚点保留', () => {
    expect(sha256(SCRIPT)).toBe(HEAD_SCRIPT)
    expect(sha256(STYLE)).toBe(HEAD_STYLE)
    expect(SCRIPT).toContain('createLatestGate')
    expect(SCRIPT).toContain('listGate.isLatest')
    expect(SCRIPT).toContain('detailGate.isLatest')
    expect(SCRIPT).toContain('async function load')
    expect(SCRIPT).toContain('validateEventTimeRange')
    expect(SCRIPT).toContain('const emptyText')
    expect(SCRIPT).not.toContain('role="region"')
    expect(STYLE).not.toContain('role="region"')
    expect(STYLE).not.toContain('@tap')
  })

  it('⑥守卫键盘可达/视觉锚点保留、职责边界清晰', () => {
    expect(SRC).toContain('<view class="page ai-surface-gradient">')
    expect(SRC).toContain('class="tab ai-brand-fill"')
    expect(SRC).toContain('aria-label="新建日历"')
    expect((SRC.match(/aria-label="重新加载日程"/g) ?? []).length).toBe(2)
    expect((SRC.match(/role="button"/g) ?? []).length).toBeGreaterThanOrEqual(9)
    expect((SRC.match(/@keydown\.enter=/g) ?? []).length).toBeGreaterThanOrEqual(9)
    expect((SRC.match(/@keydown\.space\.prevent=/g) ?? []).length).toBeGreaterThanOrEqual(9)
    expect(SRC).not.toContain('href="#"')
    expect(opsSlice).not.toContain('v-for="e in events"')
    expect(listSlice).not.toContain('v-if="detailLoading"')
    expect(detailSlice).not.toContain('class="sub-row"')
  })
})
