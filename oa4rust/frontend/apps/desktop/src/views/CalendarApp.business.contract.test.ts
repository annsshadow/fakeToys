// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

/**
 * A 类页面业务化契约：工作日历默认视图必须是任务导向的日程管理界面，
 * 而不是把 /* 端点平铺成调试按钮。断言只取 <template> 段，
 * <script setup> 的 API 调用与 handler 定义完整保留。
 */
describe('CalendarApp 业务视图契约', () => {
  const source = readFileSync(fileURLToPath(new URL('./CalendarApp.vue', import.meta.url)), 'utf8')
  const template = source.slice(source.indexOf('<template>'), source.indexOf('</template>'))

  it('默认视图提供日历头部、范围切换、月历网格与日程业务区块', () => {
    expect(template).toContain('工作日历')
    for (const id of [
      'calendar-header',
      'calendar-scope-tabs',
      'calendar-month-grid',
      'calendar-day-events',
      'calendar-event-manager',
    ]) {
      expect(template, `缺少业务区块 data-testid: ${id}`).toContain(`data-testid="${id}"`)
    }
  })

  it('月历网格保留星期头与日期单元格', () => {
    expect(template).toContain('calendar-grid')
    expect(template).toContain('weekday-row')
    expect(template).toContain('days-grid')
    expect(template).toMatch(/v-for="cell in calendarCells"/)
    expect(template).toContain('class="day-cell"')
  })

  it('日程管理区有新建日程表单与当日日程列表', () => {
    const compose = template.slice(template.indexOf('cal-compose'))
    expect(compose).toContain('<form')
    expect(compose).toContain('type="datetime-local"')
    expect(compose).toMatch(/<button[^>]*type="submit"/)
    expect(template).toContain('当日日程')
  })

  it('日历范围切换为我的/公共日历 tab，非端点按钮', () => {
    expect(template).toContain('我的日历')
    expect(template).toContain('公共日历')
    expect(template).toMatch(/role="tablist"/)
  })

  it('默认视图不渲染 /* 端点调试按钮，但保留 R311 建日历业务入口', () => {
    expect(template).not.toContain('/api/')
    // calWriteCE 已不是端点调试 handler，而是 R311 新建日历业务入口（calendar-create-entry），故不在清单。
    // t11：这些 handler 已从源码删除；断言升级为「函数定义不存在」，把函数加回源码即变红。
    for (const handler of ['loadCalSettings', 'calWrite', 'calMore', 'loadCalCoreEntities']) {
      expect(source, '端点调试 handler 应已删除: ' + handler).not.toContain('function ' + handler + '(')
    }
    expect(template, 'R311 建日历入口必须可见').toContain('data-testid="calendar-create-entry"')
    expect(template, 'R311 建日历表单必须存在').toContain('data-testid="calendar-create-form"')
  })
})
