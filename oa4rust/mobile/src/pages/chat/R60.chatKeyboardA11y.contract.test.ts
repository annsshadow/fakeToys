// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R60 RED→GREEN 契约：聊天页 4 处伪按钮键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * :245 retry/loadHistory、:251 retry/loadOlder、:254 load-older/loadOlder、:263 new-msg/scrollToLatest
 * 各补 role=button + tabindex=0 + aria-label(语义准确含上下文) + @keydown.enter.prevent/.space.prevent
 * 逐字复用原 @tap handler；@tap 原行为零改、无新增独立 handler（send 原生 button 天然可达禁改）。
 * 行为级活断言：按行定位 + attr() 逐字比对 @tap/@keydown handler 一致，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * script/style 分段 SHA256 逐字锁死 HEAD==WT，纯 template 属性补充零越界。
 * 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const src = readFileSync(resolve(here, 'chat.vue'), 'utf8')
const allLines = src.split('\n')
const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')
const SCRIPT_SHA = '7df498f2249a647a6f650c394915d1fba9ba6ebc0f0fef575706521fd1a854d2'
const STYLE_SHA = '7a7f32d740c5d31ff48f348728190c44286001b62112830d1637e8b919ef61db'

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

type Target = { key: string; hit: { line: number; text: string }; tap: string; label: string | null; dynamic: boolean }
function four(): Target[] {
  const retries = linesWith('class="retry-btn"')
  expect(retries.length, 'retry-btn 恰 2 处').toBe(2)
  const hist = retries.find((x) => x.text.includes('@tap="loadHistory"'))
  const older = retries.find((x) => x.text.includes('@tap="loadOlder"'))
  expect(hist, '缺 retry/loadHistory').toBeDefined()
  expect(older, '缺 retry/loadOlder').toBeDefined()
  return [
    { key: 'retry-history', hit: hist as { line: number; text: string }, tap: 'loadHistory', label: '重试加载聊天历史', dynamic: false },
    { key: 'retry-older', hit: older as { line: number; text: string }, tap: 'loadOlder', label: '重试加载更早消息', dynamic: false },
    { key: 'load-older', hit: lineWith('class="load-older"'), tap: 'loadOlder', label: '加载更早的聊天消息', dynamic: false },
    { key: 'new-msg', hit: lineWith('class="new-msg"'), tap: 'scrollToLatest', label: null, dynamic: true },
  ]
}

describe('R60 聊天页伪按钮键盘可达契约', () => {
  it('① 四处补 a11y 属性：role=button / tabindex=0 / aria-label / enter+space keydown', () => {
    const ts = four()
    expect(ts.length).toBe(4)
    ts.forEach(({ hit, label, dynamic, key }) => {
      a11yAttrs(hit.text)
      if (dynamic) {
        expect(hit.text, key + ' 须用动态 label 含 pendingCount').toContain(':aria-label=')
        expect(hit.text).toContain('pendingCount')
      } else {
        expect(hit.text, key + ' 须含语义 label').toContain('aria-label="' + label + '"')
      }
      expect(hit.line, key + ' 行号须落 template 区').toBeGreaterThan(229)
      expect(hit.line, key + ' 行号须落 template 区').toBeLessThan(273)
    })
  })

  it('② 四处按行分组 @tap 原行为保留：loadHistory×1 / loadOlder×2 / scrollToLatest×1', () => {
    expect(linesWith('@tap="loadHistory"').length).toBe(1)
    expect(linesWith('@tap="loadOlder"').length).toBe(2)
    expect(linesWith('@tap="scrollToLatest"').length).toBe(1)
    const ts = four()
    expect(ts.map((t) => t.tap)).toEqual(['loadHistory', 'loadOlder', 'loadOlder', 'scrollToLatest'])
    ts.forEach(({ hit, tap }) => {
      expect(attrValue(hit.text, '@tap')).toBe(tap)
    })
    expect(four()[0].hit.text).toContain('>重试</view>')
    expect(four()[1].hit.text).toContain('>重试</view>')
    expect(four()[2].hit.text).toContain('>加载更早消息</view>')
    expect(four()[3].hit.text).toContain('>{{ pendingCount }} 条新消息</view>')
  })

  it('③ 行为级活断言：四处 keydown 与 @tap 逐字复用同一 handler（决定性核心）', () => {
    const ts = four()
    ts.forEach(({ hit, tap, key }) => {
      const at = attrValue(hit.text, '@tap')
      const enter = attrValue(hit.text, '@keydown.enter.prevent')
      const space = attrValue(hit.text, '@keydown.space.prevent')
      expect(at, key + ' @tap 缺失').toBe(tap)
      expect(enter, key + ' enter 必须复用 @tap handler').toBe(at)
      expect(space, key + ' space 必须复用 @tap handler').toBe(at)
    })
  })

  it('④ 无新增独立 handler：全页 keydown 行恰 4，取值仅三原 handler', () => {
    const kd = linesWith('@keydown')
    expect(kd.length, '全页 keydown 行恰 4').toBe(4)
    kd.forEach(({ text, line }) => {
      const enter = attrValue(text, '@keydown.enter.prevent')
      const space = attrValue(text, '@keydown.space.prevent')
      expect(['loadHistory', 'loadOlder', 'scrollToLatest'], 'L' + line + ' enter 须为原 handler').toContain(enter)
      expect(['loadHistory', 'loadOlder', 'scrollToLatest'], 'L' + line + ' space 须为原 handler').toContain(space)
      expect(enter).not.toBe('noop')
      expect(space).not.toBe('noop')
    })
    expect(src).not.toContain('function noop')
  })

  it('⑤ 原生 send button 未误改 + script 幂等守卫与业务链零改', () => {
    const buttons = linesWith('<button')
    expect(buttons.length, '原生 button 恰 1').toBe(1)
    buttons.forEach(({ text }) => {
      expect(text).not.toContain('@keydown')
      expect(text).not.toContain('role="button"')
      expect(text).not.toContain('tabindex')
      expect(text).toContain('class="send"')
      expect(text).toContain('@tap="send"')
    })
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    expect(scriptPart).toContain('async function loadHistory()')
    expect(scriptPart).toContain('async function loadOlder()')
    expect(scriptPart).toContain('function scrollToLatest()')
    expect(scriptPart).toContain('if (loading.value || loadingOlder.value || !historyHasMore.value) return')
    expect(scriptPart).toContain('pendingCount.value = 0')
    expect(scriptPart).toContain('if (!messageWasSent(resp))')
  })

  it('⑥ script/style SHA256 逐字零改 + R26 三分区守卫保留（三点实证 N/A）', () => {
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    const stylePart = src.slice(src.indexOf('<style'))
    expect(sha256(scriptPart), 'script 段被篡改').toBe(SCRIPT_SHA)
    expect(sha256(stylePart), 'style 段被篡改').toBe(STYLE_SHA)
    expect((src.match(/role="region"/g) ?? []).length, 'R26 三分区 role=region 恰 3').toBe(3)
    expect(src).toContain('aria-label="会话信息"')
    expect(src).toContain('aria-label="消息记录"')
    expect(src).toContain('aria-label="消息输入"')
    expect(stylePart).not.toContain('@keydown')
    expect(stylePart).not.toContain('role="button"')
    // 三点实证 N/A：纯前端 template 键盘可达，零端点/字段/权限/id 域改动，禁硬凑。
  })
})
