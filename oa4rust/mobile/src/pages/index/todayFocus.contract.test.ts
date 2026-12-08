// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R10(t39) 移动端首页「今日焦点」内容重构契约。
 * 行为级/结构级验证（mobile 测试为 node 环境，无法挂载 .vue）：
 *  - 今日焦点聚合区消费 pendingBadgeText/todayRecords/notices 三项真实状态，无造假占位；
 *  - 公告摘要预览取 notices 前 3 条标题+时间，点击走既有 viewNotice，空态不造假；
 *  - 焦点区为纯增量，不删除/不改动 R540/R1 锁定锚点，且无十六进制颜色。
 * 禁止删断言伪绿：删焦点区或改回死控件（硬编码占位）必须变红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const source = readFileSync(resolve(import.meta.dirname, 'index.vue'), 'utf8')

function sliceBy(startAnchor: string, endAnchor: string): string {
  const a = source.indexOf(startAnchor)
  expect(a, `缺少锚点 ${startAnchor}`).toBeGreaterThan(-1)
  const b = source.indexOf(endAnchor, a + startAnchor.length)
  expect(b, `缺少锚点 ${endAnchor}`).toBeGreaterThan(a)
  return source.slice(a, b)
}

function focusBlock(): string {
  return sliceBy('<!-- today-focus:start -->', '<!-- today-focus:end -->')
}
function scriptBlock(): string {
  return sliceBy('<script setup', '</script>')
}
function computedBody(from: string, to: string): string {
  const s = scriptBlock()
  return s.slice(s.indexOf(from), s.indexOf(to))
}

describe('R10 首页今日焦点内容重构契约', () => {
  it('焦点区真实消费待办/出勤/公告三项响应式状态，无硬编码占位', () => {
    const body = computedBody('const todayFocus', 'const noticePreview')
    expect(body).toContain('const todayFocus = computed(() => {')
    expect(body).toContain('pendingBadgeText.value')
    expect(body).toContain('todayRecords.value')
    expect(body).toContain('notices.value')
    expect(body).toContain('noticesError.value')
    const focus = focusBlock()
    // 模板插值消费 computed（非死控件、非硬编码数字）
    expect(focus).toContain('todayFocus.pending')
    expect(focus).toContain('todayFocus.attendance')
    expect(focus).toContain('todayFocus.notice')
    expect(focus).not.toMatch(/待办\s+\d/)
  })

  it('公告摘要预览取前 3 条标题+时间，点击走 viewNotice，空态不造假', () => {
    const body = computedBody('const noticePreview', 'function onQuickActionSelect')
    expect(body).toContain('notices.value.slice(0, 3)')
    const focus = focusBlock()
    expect(focus).toContain('v-for="n in noticePreview"')
    expect(focus).toContain('@tap="viewNotice = n"')
    expect(focus).toContain('@keydown.enter="viewNotice = n"')
    expect(focus).toContain('@keydown.space.prevent="viewNotice = n"')
    expect(focus).toContain(':aria-label="n.title')
    expect(focus).toContain('n.createTime')
    // 空态：role=alert 且文案来自真实 computed（反映 noticesError），非造假
    expect(focus).toMatch(/v-if="noticePreview\.length === 0"[^>]*role="alert"/)
    expect(focus).toContain('{{ todayFocus.notice }}')
  })

  it('焦点区为纯增量：R540/R1 锁定锚点数量与关键 handler 不变', () => {
    const lines = source.split('\n')
    expect(lines.filter((l) => l.includes('stat-card ai-brand-fill ai-pressable')).length).toBe(2)
    expect(lines.filter((l) => l.includes('class="cell ai-pressable"')).length).toBe(9)
    expect(lines.filter((l) => l.includes('class="notice o2-list-row is-actionable"')).length).toBe(1)
    expect(source).toContain('function goTab(url: string)')
    expect(source).toContain('const TAB_BAR_PAGES')
    // 焦点区不得引入十六进制颜色（design-tokens 契约）
    const style = source.slice(source.indexOf('<style'))
    expect(style).not.toMatch(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/)
  })
})
