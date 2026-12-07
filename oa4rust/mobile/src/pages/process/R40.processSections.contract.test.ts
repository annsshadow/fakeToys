// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './process.vue')
const SRC = readFileSync(P, 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

const HEAD_SCRIPT = '9ae914baec10a4d3f5caa445d7f815f271468c68a2f5aeed4f11e313ccd64d41'
const HEAD_STYLE = 'b32523247a4ff55b9f085069215a1d95b031d15edebea138e81d2f2892161e29'

const A_OPEN = '<view class="process-section" role="region" aria-label="流程筛选">'
const B_OPEN = '<view class="process-section" role="region" aria-label="流程列表">'
const C_OPEN = '<view class="process-section" role="region" aria-label="流程详情">'
const TPL_END = '</template>'

function between(start: string, end: string): string {
  const a = SRC.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = SRC.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return SRC.slice(a + start.length, b)
}

const filterSlice = between(A_OPEN, B_OPEN)
const listSlice = between(B_OPEN, C_OPEN)
const detailSlice = between(C_OPEN, TPL_END)
const SCRIPT = SRC.slice(0, SRC.indexOf('<template>'))
const STYLE = SRC.slice(SRC.indexOf('<style scoped>'))

describe('R40 process.vue 流程列表页三分区 IA 契约', () => {
  it('①三分区 role=region 顺序与切片归属', () => {
    expect((SRC.match(/role="region"/g) ?? []).length).toBe(3)
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(SRC.match(/aria-label="流程筛选"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="流程列表"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="流程详情"/g)?.length ?? 0).toBe(1)
    expect(filterSlice).toContain('class="tabs"')
    expect(filterSlice).toContain('@tap="switchTab(t.key)"')
    expect(filterSlice).not.toContain('class="list"')
    expect(listSlice).toContain('class="skeleton"')
    expect(listSlice).toContain('class="list"')
    expect(listSlice).toContain('class="footer"')
    expect(listSlice).not.toContain('class="mask"')
    expect(detailSlice).toContain('class="mask"')
    expect(detailSlice).toContain('class="fab"')
    expect(detailSlice).toContain('@tap="closeDetail"')
    expect(detailSlice).not.toContain('class="tabs"')
  })

  it('②三分区顶层开标签严格相邻 b=a+1/c=b+1，禁 spacer 插空', () => {
    const openings = SRC.split('\n').filter((l) => /^ {4}<view\b/.test(l))
    expect(openings.length).toBe(3)
    const a = openings.findIndex((l) => l.includes('aria-label="流程筛选"'))
    expect(a).toBeGreaterThanOrEqual(0)
    expect(openings[a + 1]).toContain('aria-label="流程列表"')
    expect(openings[a + 2]).toContain('aria-label="流程详情"')
  })

  it('③B 区四态互斥链严格相邻 loading-error-empty-list 且 footer 紧随', () => {
    const opens = listSlice.split('\n').filter((l) => /^ {6}<view\b/.test(l))
    const i = opens.findIndex((l) => l.includes('v-if="loading && rows.length === 0"'))
    expect(i, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(opens[i + 1], 'error 态未紧随 loading').toContain('v-else-if="rows.length === 0 && loadError"')
    expect(opens[i + 2], 'empty 态未紧随 error').toContain('v-else-if="rows.length === 0"')
    expect(opens[i + 3], 'list 未紧随 empty').toContain('v-else class="list"')
    expect(opens[i + 4], 'footer 未紧随 list').toContain('class="footer"')
  })

  it('④真消费无死控件，字段按名取值禁位置拆分', () => {
    const acts = [
      '@tap="switchTab(t.key)"',
      '@tap="loadFirst"',
      '@tap="openDetail(row, i)"',
      "@tap.stop=\"act(row, 'reject')\"",
      "@tap.stop=\"act(row, 'approve')\"",
      '@tap="loadMore"',
      '@tap="closeDetail"',
      "@tap=\"actDetail('reject')\"",
      "@tap=\"actDetail('approve')\"",
      '@tap="goStart"',
    ]
    for (const t of acts) {
      expect(SRC, t).toContain(t)
    }
    expect(listSlice).not.toContain('href="#"')
    expect(detailSlice).not.toContain('href="#"')
    expect(filterSlice).not.toContain('href="#"')
    expect(SRC).not.toContain(".split(' · ')")
    expect(SRC.slice(SRC.indexOf('<template>'), SRC.indexOf('</template>'))).not.toMatch(/\[[01]\]/)
    const summary = SCRIPT.slice(
      SCRIPT.indexOf('const detailSummary'),
      SCRIPT.indexOf('const detailSummary') + 760,
    )
    expect(summary).toContain('taskStatus')
    expect(summary).toContain('workStatus')
    expect(summary).toContain('applicationName')
  })

  it('⑤script/style 逐字零改与业务守卫锚点保留', () => {
    expect(sha256(SCRIPT)).toBe(HEAD_SCRIPT)
    expect(sha256(STYLE)).toBe(HEAD_STYLE)
    expect(SCRIPT).toContain('detailGate.isLatest')
    expect(SCRIPT).toContain('pageGate')
    expect(SCRIPT).toContain('onceAction')
    expect(SCRIPT).toContain('const detailSummary')
    expect(SCRIPT).not.toContain('role="region"')
    expect(STYLE).not.toContain('role="region"')
    expect(STYLE).not.toContain('@tap')
  })

  it('⑥守卫样式锚点保留、职责边界无死控件', () => {
    expect(SRC).toContain('<view class="page ai-surface-gradient">')
    expect(SRC).toContain('class="tab ai-brand-fill"')
    expect(SRC).toContain('data-testid="h5-process-detail-title"')
    expect(SRC).toContain('data-testid="h5-process-title"')
    expect(SRC).toContain('role="alert"')
    expect(SRC).not.toContain('href="#"')
    expect(filterSlice).not.toContain('class="list"')
    expect(listSlice).not.toContain('class="mask"')
    expect(detailSlice).not.toContain('switchTab')
  })
})
