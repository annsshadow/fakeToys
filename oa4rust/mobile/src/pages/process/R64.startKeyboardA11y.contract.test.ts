// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R64 RED→GREEN 契约：start.vue 四处伪按钮键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * :280/:286 retry@tap=loadProcesses、:288-295 proc-item @tap=pickProcess(p)、:313 retry@tap=loadBoundForm(selectedProcessId)
 * 各补 role=button + tabindex=0 + aria-label(:294 动态含 p.name) + @keydown.enter.prevent/.space.prevent
 * 逐字复用原 @tap handler；@tap 原行为零改、无新增独立 handler。
 * ★proc-item 跨 8 行多行标签（@tap 在 L294）：elem() 先聚合整标签再解析属性，禁套单行 linesWith 漏检。
 * 行为级活断言：attr() 逐字比对 @tap/@keydown handler 一致，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * script/style 分段 SHA256 逐字锁死 HEAD==WT（与 R38 守卫逐字一致），纯 template 属性补充零越界。
 * 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动，禁硬凑端点链路。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'start.vue'), 'utf8')
const LINES = src.split('\n')
const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')

// 与 R38.startSections HEAD_SCRIPT/HEAD_STYLE 逐字同源（readFileSync 原文口径）
const SCRIPT_SHA = 'e4deba573c34c4098b79bcb57e77147cd1d2e4e9abbdc5e9438b4001ac1f9769'
const STYLE_SHA = '84eba93b2b92e26ad2a2ff5f18019186a74fcf63dbfdbaf68b8473f01a60e410'

function linesWith(needle: string): { line: number; text: string }[] {
  return LINES.map((text, i) => ({ line: i + 1, text })).filter((x) => x.text.includes(needle))
}
function lineWith(needle: string): { line: number; text: string } {
  const hit = linesWith(needle)[0]
  expect(hit, '缺少锚点: ' + needle).toBeDefined()
  return hit
}
function attr(text: string, name: string): string {
  const key = name + '="'
  const i = text.indexOf(key)
  if (i < 0) return ''
  const s = i + key.length
  const e = text.indexOf('"', s)
  return e < 0 ? '' : text.slice(s, e)
}
function countOccurrences(s: string, needle: string): number {
  let n = 0, i = 0
  while ((i = s.indexOf(needle, i)) >= 0) { n++; i += needle.length }
  return n
}

type Target = { name: string; start: number; end: number; tap: string; label: string; dynamic: boolean }
// proc-item 聚合 L288-295（8 行多行标签）；其余三处为单行元素。
const TARGETS: Target[] = [
  { name: 'retry-a',    start: 280, end: 280, tap: 'loadProcesses',                  label: '重试加载流程列表', dynamic: false },
  { name: 'retry-b',    start: 286, end: 286, tap: 'loadProcesses',                  label: '重试加载流程列表', dynamic: false },
  { name: 'proc-item',  start: 288, end: 295, tap: 'pickProcess(p)',                 label: '选择流程',         dynamic: true  },
  { name: 'retry-form', start: 313, end: 313, tap: 'loadBoundForm(selectedProcessId)', label: '重试加载表单',   dynamic: false },
]
function elem(t: Target): { startLine: number; endLine: number; text: string } {
  const text = LINES.slice(t.start - 1, t.end).join('\n')
  expect(text, t.name + ' 锚点 @tap="' + t.tap + '" 须存在（行号漂移则失败）').toContain('@tap="' + t.tap + '"')
  return { startLine: t.start, endLine: t.end, text }
}

describe('R64 start.vue 四处伪按钮键盘可达契约', () => {
  it('① 四处伪按钮均补齐 role=button + tabindex=0 + aria-label(:294 动态含 p.name) + enter/space keydown', () => {
    TARGETS.forEach((t) => {
      const { text, startLine, endLine } = elem(t)
      expect(text, t.name + ' role=button').toContain('role="button"')
      expect(text, t.name + ' tabindex=0').toContain('tabindex="0"')
      if (t.dynamic) {
        expect(attr(text, ':aria-label'), t.name + ' 动态 label 须含 p.name').toContain('p.name')
      } else {
        expect(attr(text, 'aria-label'), t.name + ' 静态 label').toBe(t.label)
      }
      expect(attr(text, '@keydown.enter.prevent').length, t.name + ' 缺 enter').toBeGreaterThan(0)
      expect(attr(text, '@keydown.space.prevent').length, t.name + ' 缺 space').toBeGreaterThan(0)
      expect(startLine, t.name + ' 须落 template 区').toBeGreaterThanOrEqual(269)
      expect(endLine, t.name + ' 须落 template 区').toBeLessThanOrEqual(413)
    })
  })

  it('② 四处 @tap 原 handler 逐字保留（错误态恢复入口 + 选择 + 表单重试）', () => {
    TARGETS.forEach((t) => {
      expect(attr(elem(t).text, '@tap'), t.name + ' @tap 原 handler').toBe(t.tap)
    })
    expect(src).toContain('@tap="loadProcesses"')
    expect(src).toContain('@tap="pickProcess(p)"')
    expect(src).toContain('@tap="loadBoundForm(selectedProcessId)"')
    expect(src).toContain('@tap="submit"')
    expect(src).toContain('@tap="pickAttachment(f)"')
  })

  it('③ 行为级活断言：四处 keydown 与 @tap 逐字复用同一 handler（决定性核心）', () => {
    TARGETS.forEach((t) => {
      const text = elem(t).text
      const tap = attr(text, '@tap')
      expect(tap, t.name + ' @tap 缺失').toBe(t.tap)
      expect(attr(text, '@keydown.enter.prevent'), t.name + ' enter 必须复用 @tap handler').toBe(tap)
      expect(attr(text, '@keydown.space.prevent'), t.name + ' space 必须复用 @tap handler').toBe(tap)
    })
  })

  it('④ 全页 keydown 恰四处（enter/space 各 4），submit/attach-btn/input/attach-del 未误改', () => {
    expect(countOccurrences(src, '@keydown.enter.prevent="')).toBe(4)
    expect(countOccurrences(src, '@keydown.space.prevent="')).toBe(4)
    expect(src).not.toContain('function noop')
    const submit = lineWith('class="submit ai-brand-fill"')
    expect(submit.text, 'submit 写操作不新增键盘属性').not.toContain('@keydown')
    expect(submit.text).toContain('@tap="submit"')
    const attach = lineWith('class="attach-btn"')
    expect(attach.text, 'attach-btn 原生 button 天然可达不新增属性').not.toContain('@keydown')
    expect(attach.text).toContain('@tap="pickAttachment(f)"')
    const titleInput = lineWith('v-model="title"')
    expect(titleInput.text).not.toContain('@keydown')
    const del = lineWith('class="attach-del"')
    expect(del.text, 'attach-del 禁纳入').not.toContain('@keydown')
    expect(del.text).toContain('@tap="removeAttachment(f, a.id)"')
  })

  it('⑤ script 幂等守卫锚点零改：loadProcesses/pickProcess/loadBoundForm', () => {
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    expect(scriptPart).toContain('async function loadProcesses()')
    expect(scriptPart).toContain('processApi.startableProcesses()')
    expect(scriptPart).toContain('function pickProcess(p: { id: string; name: string }): void')
    expect(scriptPart).toContain('if (p.id === selectedProcessId.value) return')
    expect(scriptPart).toContain('async function loadBoundForm(processId: string): Promise<void>')
    expect(scriptPart).toContain('formGate.begin()')
    expect(scriptPart).toContain('formGate.isLatest(token)')
    expect(scriptPart).not.toContain('role="button"')
    expect(scriptPart).not.toContain('@keydown')
  })

  it('⑥ script/style SHA256 HEAD==WT 逐字零改 + R38 三分区守卫保留（三点实证 N/A）', () => {
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    const stylePart = src.slice(src.indexOf('<style'))
    expect(sha256(scriptPart), 'script 段被篡改').toBe(SCRIPT_SHA)
    expect(sha256(stylePart), 'style 段被篡改').toBe(STYLE_SHA)
    expect(countOccurrences(src, 'role="region"'), 'R38 三分区 role=region 恰 3').toBe(3)
    expect(src).toContain('aria-label="流程选择"')
    expect(src).toContain('aria-label="工作信息"')
    expect(src).toContain('aria-label="发起操作"')
    expect(stylePart).not.toContain('@keydown')
    expect(stylePart).not.toContain('role="button"')
  })
})
