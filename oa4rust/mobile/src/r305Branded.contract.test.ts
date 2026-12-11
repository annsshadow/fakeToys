// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const root = resolve(process.cwd())
const read = (rel: string) => readFileSync(resolve(root, 'src/pages', rel), 'utf8')

const targets: Array<[string, RegExp]> = [
  ['process/process.vue', /class="o2-tab"/],
  ['process/start.vue', /class="submit ai-brand-fill"/],
  ['attendance/attendance.vue', /class="o2-cta-btn"/],
  ['doc/doc.vue', /class="o2-empty-guide"/],
  ['contacts/contacts.vue', /class="o2-cta-btn"/],
  ['calendar/calendar.vue', /class="o2-tab"/],
  ['collect/collect.vue', /class="o2-empty-guide"/],
  ['browse/browse.vue', /class="o2-tab"/],
  ['search/search.vue', /class="o2-cta-btn"[^>]*@tap="doSearch"/],
  ['recycle/recycle.vue', /class="o2-empty-guide"/],
  ['mine/mine.vue', /class="card[^"]*ai-brand-fill"/],
]

describe('R305 H5 品牌渐变实心深度消费', () => {
  it.each(targets)('%s 主锚点挂载 ai-brand-fill', (rel, pattern) => {
    expect(read(rel)).toMatch(pattern)
  })

  it('on 态页签容器持有共享 o2-tabs 容器锚点', () => {
    for (const rel of ['calendar/calendar.vue', 'browse/browse.vue']) {
      expect(read(rel)).toContain('<view class="o2-tabs">')
    }
  })

  it('不回退 t25 日历 data 信封归一化', () => {
    const source = read('calendar/calendar.vue')
    expect(source).toContain("import { normalizeCalendarRows } from './calendarEnvelope'")
    expect(source).toContain('calendars.value = normalizeCalendarRows(cals.data)')
  })

  it('不回退 t32 空态引导文案与入口', () => {
    const cases: Array<[string, string]> = [
      ['collect/collect.vue', '暂无收藏'],
      ['browse/browse.vue', '暂无数据'],
      ['recycle/recycle.vue', '回收站为空'],
      ['doc/doc.vue', 'o2-cta-link'],
    ]
    for (const [rel, literal] of cases) expect(read(rel)).toContain(literal)
  })

  it('骨架屏与共享组件类在 App.vue 引入的 mobile-components.css 中落地', () => {
    const app = readFileSync(resolve(root, 'src/App.vue'), 'utf8')
    const shared = readFileSync(resolve(root, 'src/theme/mobile-components.css'), 'utf8')
    expect(app).toContain('@import')
    expect(app).toContain('mobile-components.css')
    expect(app + shared).toContain('.o2-skeleton')
    expect(app).toContain('.ai-skeleton-list')
    const pages = [
      'contacts/contacts.vue',
      'process/process.vue',
      'attendance/attendance.vue',
      'calendar/calendar.vue',
      'collect/collect.vue',
      'browse/browse.vue',
      'doc/doc.vue',
      'search/search.vue',
      'recycle/recycle.vue',
      'process/start.vue',
    ]
    for (const rel of pages) {
      const source = read(rel)
      expect(/class="[^"]*(o2-skeleton|ai-skeleton-list|ai-skeleton-line|o2-list-row|o2-retry)[^"]*"/.test(source), rel).toBe(true)
    }
  })
})