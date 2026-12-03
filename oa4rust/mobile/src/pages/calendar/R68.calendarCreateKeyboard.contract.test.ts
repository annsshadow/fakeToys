// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R68 RED→GREEN 契约：calendar.vue:296「新建日历」按钮键盘可达补全（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * :296 原 role=button 缺 tabindex/@keydown，键盘完全无法激活 → 补 tabindex=0 +
 * @keydown.enter.prevent/.space.prevent 逐字复用原 @tap=toggleCalendarForm（同页 :297/:303 范式）。
 * 行为级活断言：attr() 逐字比对 @tap/@keydown handler 一致，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动；toggleCalendarForm 纯本地取反幂等零写。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const src = readFileSync(resolve(here, 'calendar.vue'), 'utf8')
const pages = resolve(here, '..')
const LINES = src.split('\n')
const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')

const SCRIPT_SHA = 'f2864238b51851a1233a7d13bb6a730d94764af27b82f1cb8a26d71aded298ef'
const STYLE_SHA = 'ded92c8fcc3812d72af82d2c1fb8fc5ae09a2989acead79974fa840614c3acba'
const TPL_START = 284
const TPL_END = 365
const NEW_TAG = '<text class="calendar-create-btn ai-brand-fill" role="button" tabindex="0" aria-label="新建日历" @tap="toggleCalendarForm" @keydown.enter.prevent="toggleCalendarForm" @keydown.space.prevent="toggleCalendarForm">'
const GUARDS = [
  'R540.h5PressableKeyboard.contract.test.ts',
  'R542.messageKeyboardA11y.contract.test.ts',
  'R544.processKeyboardA11y.contract.test.ts',
  'R546.contactsKeyboardA11y.contract.test.ts',
  'R548.browseKeyboardA11y.contract.test.ts',
  'R550.calendarKeyboardA11y.contract.test.ts',
]

function linesWith(needle: string): { line: number; text: string }[] {
  return LINES.map((text, i) => ({ line: i + 1, text })).filter((x) => x.text.includes(needle))
}
function attr(text: string, name: string): string {
  const key = name + '="'
  const i = text.indexOf(key)
  if (i < 0) return ''
  const s = i + key.length
  const e = text.indexOf('"', s)
  return e < 0 ? '' : text.slice(s, e)
}
function targetLine(): { line: number; text: string } {
  const hits = linesWith('class="calendar-create-btn ai-brand-fill"').filter((x) => x.text.includes('@tap="toggleCalendarForm"'))
  expect(hits.length, 'calendar.vue 内目标按钮须恰 1 处').toBe(1)
  return hits[0]
}

describe('R68 calendar.vue 新建日历按钮键盘可达契约', () => {
  it('① :296 补 role=button + tabindex=0 + aria-label=新建日历 + enter/space keydown，落 template 区', () => {
    const { line, text } = targetLine()
    expect(line, '目标落 template 区').toBeGreaterThanOrEqual(TPL_START)
    expect(line, '目标落 template 区').toBeLessThanOrEqual(TPL_END)
    expect(text, 'role=button').toContain('role="button"')
    expect(text, 'tabindex=0').toContain('tabindex="0"')
    expect(attr(text, 'aria-label'), 'aria-label 静态=新建日历').toBe('新建日历')
    expect(attr(text, '@keydown.enter.prevent').length, '缺 enter.prevent').toBeGreaterThan(0)
    expect(attr(text, '@keydown.space.prevent').length, '缺 space.prevent').toBeGreaterThan(0)
  })

  it('② @tap="toggleCalendarForm" 原 handler 逐字保留 + 子文本未改', () => {
    const { text } = targetLine()
    expect(attr(text, '@tap'), '@tap 原 handler 须逐字保留').toBe('toggleCalendarForm')
    expect(text, '子文本未改').toContain('>+新建日历</text>')
  })

  it('③ 决定性：enter/space keydown handler 逐字 === @tap handler', () => {
    const { text } = targetLine()
    const tap = attr(text, '@tap')
    expect(attr(text, '@keydown.enter.prevent'), 'enter 须复用 @tap').toBe(tap)
    expect(attr(text, '@keydown.space.prevent'), 'space 须复用 @tap').toBe(tap)
  })

  it('④ 全页 keydown 行数精确 10（原 9 处范式未误改）', () => {
    expect(linesWith('@keydown').length, 'keydown 行数应=10').toBe(10)
    const compose = linesWith('class="compose-btn"')[0]
    expect(compose?.text, ':297 范式未误改').toContain('@keydown.enter="toggleCompose"')
    expect(compose?.text, ':297 范式未误改').toContain('@keydown.space.prevent="toggleCompose"')
    const submit = linesWith('@tap="submitCalendar"')[0]
    expect(submit?.text, ':303 范式未误改').toContain('@keydown.enter="submitCalendar"')
    expect(submit?.text, ':303 范式未误改').toContain('@keydown.space.prevent="submitCalendar"')
  })

  it('⑤ script/style SHA256 逐字锁死 + role=region 恰 3 + toggleCalendarForm 幂等只读锚点', () => {
    const tpl = src.indexOf('<template>')
    const style = src.indexOf('<style')
    expect(sha256(src.slice(0, tpl)), 'script SHA HEAD==WT').toBe(SCRIPT_SHA)
    expect(sha256(src.slice(style)), 'style SHA HEAD==WT').toBe(STYLE_SHA)
    const count = (s: string, n: string): number => s.split(n).length - 1
    expect(count(src, 'role="region"'), 'role=region 恰 3').toBe(3)
    const script = src.slice(0, tpl)
    expect(script, 'handler 签名保留').toContain('function toggleCalendarForm(): void {')
    expect(script, '纯本地取反幂等零写').toContain('showCalendarForm.value = !showCalendarForm.value')
    const fn = script.slice(script.indexOf('function toggleCalendarForm(): void {'))
    const body = fn.slice(0, fn.indexOf('\n}'))
    expect(body, 'toggleCalendarForm 无 API 无写').not.toMatch(/\b(fetch|axios|request|\.post|\.put|\.delete|\.api|calendarApi)\b/i)
  })

  it('⑥ 6 份守卫契约同步新开标签串（禁删断言/软化/it.skip）+ 三点实证 N/A 诚实', () => {
    for (const g of GUARDS) {
      const text = readFileSync(resolve(pages, g), 'utf8')
      expect(text, `${g} 须同步新开标签串`).toContain(NEW_TAG)
      expect(text, `${g} 禁用 it.skip`).not.toContain('it.skip')
      expect(text, `${g} 须保留 toContain 断言`).toContain('toContain')
    }
    // 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动，禁硬凑链路
    expect(src, 'handler 仍为纯本地取反').toContain('showCalendarForm.value = !showCalendarForm.value')
  })
})
