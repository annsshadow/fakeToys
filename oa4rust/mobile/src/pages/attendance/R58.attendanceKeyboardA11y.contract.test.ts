// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R58 RED→GREEN 契约：考勤页 4 处 retry-btn 伪按钮键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * 两处 load()（今日打卡错误态/错误横幅）+ 两处 loadMine()（月度概览/考勤明细错误态）
 * 补 role=button + tabindex=0 + aria-label + @keydown.enter.prevent/.space.prevent 复用原 handler；
 * @tap 原行为零改、无新增独立 handler、5 个原生 button 天然可达禁改。
 * 行为级活断言：按行定位 + 逐字比对 @tap/@keydown handler 一致，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * script/style 分段 SHA256 逐字锁死 HEAD==WT，纯 template 属性补充零越界。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const src = readFileSync(resolve(here, 'attendance.vue'), 'utf8')
const allLines = src.split('\n')
const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')
const SCRIPT_SHA = '17b4a1417e52603687d6e5c13279c2f2a930f39af71b63f9e78e28cacfb193d4'
const STYLE_SHA = 'd6a23d94fb27b69a708f3ec8ba048d485499ab85f91f53aa3f0ea8488aa34c97'

function linesWith(needle: string): { line: number; text: string }[] {
  return allLines.map((text, i) => ({ line: i + 1, text })).filter((x) => x.text.includes(needle))
}
function lineWith(needle: string): { line: number; text: string } {
  const hit = linesWith(needle)[0]
  expect(hit, '缺少锚点: ' + needle).toBeDefined()
  return hit
}
function a11yAttrs(text: string): void {
  expect(text).toContain('role="button"')
  expect(text).toContain('tabindex="0"')
  expect(text).toMatch(/aria-label=/)
  expect(text).toContain('@keydown.enter.prevent=')
  expect(text).toContain('@keydown.space.prevent=')
}
function attrValue(text: string, attr: string): string {
  const key = attr + '="'
  const i = text.indexOf(key)
  if (i < 0) return ''
  const start = i + key.length
  return text.slice(start, text.indexOf('"', start))
}

describe('R58 考勤页 retry-btn 伪按钮键盘可达契约', () => {
  it('① 四处 retry-btn 补 a11y 属性且保留原 handler（固定 label）', () => {
    const retries = linesWith('class="retry-btn"')
    expect(retries.length).toBe(4)
    retries.forEach(({ text }) => {
      a11yAttrs(text)
      expect(text).toContain('aria-label="重试加载"')
      expect(text).toContain('>重试</view>')
      expect(['load()', 'loadMine()']).toContain(attrValue(text, '@tap'))
    })
  })

  it('② 四处按行分组：今日打卡两处复用 load()、概览与明细两处复用 loadMine()', () => {
    const retries = linesWith('class="retry-btn"')
    expect(retries.length).toBe(4)
    const lines = retries.map((r) => r.line)
    expect(lines[0]).toBeLessThan(lines[1])
    expect(lines[1]).toBeLessThan(lines[2])
    expect(lines[2]).toBeLessThan(lines[3])
    expect(attrValue(retries[0].text, '@tap')).toBe('load()')
    expect(attrValue(retries[1].text, '@tap')).toBe('load()')
    expect(attrValue(retries[2].text, '@tap')).toBe('loadMine()')
    expect(attrValue(retries[3].text, '@tap')).toBe('loadMine()')
  })

  it('③ 行为级活断言：四处 keydown 与 @tap 逐字复用同一 handler（决定性核心）', () => {
    const retries = linesWith('class="retry-btn"')
    expect(retries.length).toBe(4)
    retries.forEach(({ text, line }) => {
      const tap = attrValue(text, '@tap')
      const enter = attrValue(text, '@keydown.enter.prevent')
      const space = attrValue(text, '@keydown.space.prevent')
      expect(enter, 'L' + line + ' enter 必须复用 @tap handler').toBe(tap)
      expect(space, 'L' + line + ' space 必须复用 @tap handler').toBe(tap)
      expect(['load()', 'loadMine()']).toContain(tap)
    })
  })

  it('④ 无新增独立 handler：仅 4 处 keydown 且取值仅 load()/loadMine()', () => {
    const keydowns = linesWith('@keydown')
    expect(keydowns.length).toBe(4)
    keydowns.forEach(({ text }) => {
      const enter = attrValue(text, '@keydown.enter.prevent')
      const space = attrValue(text, '@keydown.space.prevent')
      expect(['load()', 'loadMine()']).toContain(enter)
      expect(['load()', 'loadMine()']).toContain(space)
    })
  })

  it('⑤ 五处原生 button 天然可达未被误改，@tap 业务行为零改', () => {
    const buttons = linesWith('<button')
    expect(buttons.length).toBe(5)
    buttons.forEach(({ text }) => {
      expect(text).not.toContain('@keydown')
      expect(text).not.toContain('role="button"')
      expect(text).not.toContain('tabindex')
    })
    expect(linesWith('@tap="doCheck(\'checkIn\')"').length).toBe(1)
    expect(linesWith('@tap="doCheck(\'checkOut\')"').length).toBe(1)
    expect(linesWith('@tap="doCheckFromOut(\'checkIn\')"').length).toBe(1)
    expect(linesWith('@tap="doCheckFromOut(\'checkOut\')"').length).toBe(1)
    expect(linesWith('@tap="applyLeave"').length).toBe(1)
    expect(linesWith('@tap="load()"').length).toBe(2)
    expect(linesWith('@tap="loadMine()"').length).toBe(2)
  })

  it('⑥ script/style 分段 SHA256 逐字零改 + 三分区与破折号守卫保留', () => {
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    const stylePart = src.slice(src.indexOf('<style'))
    expect(sha256(scriptPart)).toBe(SCRIPT_SHA)
    expect(sha256(stylePart)).toBe(STYLE_SHA)
    expect(src).toContain('role="region" aria-label="今日打卡"')
    expect(src).toContain('role="region" aria-label="月度概览"')
    expect(src).toContain('role="region" aria-label="考勤明细"')
    expect(src).toContain("{{ d.date || '—' }}")
    expect(scriptPart).not.toContain('role="button"')
    expect(stylePart).not.toContain('@keydown')
  })
})
