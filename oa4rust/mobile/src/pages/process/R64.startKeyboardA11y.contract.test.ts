// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R64 RED→GREEN 契约：start.vue 四处伪按钮键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * retry@tap=loadProcesses（两处）、proc-item @tap=pickProcess(p)、retry@tap=loadBoundForm(selectedProcessId)
 * 各补 role=button + tabindex=0 + aria-label(proc-item 动态含 p.name) + @keydown.enter.prevent/.space.prevent
 * 逐字复用原 @tap handler；@tap 原行为零改、无新增独立 handler。
 * ★proc-item 是跨多行标签：elem() 先聚合整标签再解析属性，禁套单行 linesWith 漏检。
 * 行为级活断言：attr() 逐字比对 @tap/@keydown handler 一致，禁整体 sha256 静态放过。
 * t34：定位改为「按 @tap 锚点文本 + 精确出现次数」聚合标签，不再硬编码行号；
 * 行号只用于「必须落在 template 区内」的动态边界断言，语义强度不降反升（多了唯一性/计数断言）。
 * 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动，禁硬凑端点链路。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'start.vue'), 'utf8')
const LINES = src.split('\n')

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
/** 从 <view 开始扫描，跳过引号内的 >，返回开启标签真正结束的下标。 */
function openingTagEnd(text: string, from: number): number {
  let quote = ''
  for (let i = from; i < text.length; i++) {
    const ch = text[i]
    if (quote) { if (ch === quote) quote = ''; continue }
    if (ch === '"' || ch === "'") { quote = ch; continue }
    if (ch === '>') return i
  }
  return -1
}
/** template 区动态边界：不硬编码，start.vue 增删行不再造成假红。 */
function templateRegion(): { start: number; end: number } {
  const start = LINES.findIndex((l) => l.trim() === '<template>') + 1
  const end = LINES.findIndex((l, i) => i > start && l.trim() === '</template>') + 1
  expect(start, '必须有 <template>').toBeGreaterThan(0)
  expect(end, '必须有 </template>').toBeGreaterThan(start)
  return { start, end }
}

type Target = { name: string; tap: string; nth: number; total: number; label: string; dynamic: boolean }
// total 是 @tap 在整页的精确出现次数：多一处 / 少一处都失败（原行号锚点的等价强度）。
const TARGETS: Target[] = [
  { name: 'retry-a',    tap: 'loadProcesses',                  nth: 0, total: 2, label: '重试加载流程列表', dynamic: false },
  { name: 'retry-b',    tap: 'loadProcesses',                  nth: 1, total: 2, label: '重试加载流程列表', dynamic: false },
  { name: 'proc-item',  tap: 'pickProcess(p)',                 nth: 0, total: 1, label: '选择流程',         dynamic: true  },
  { name: 'retry-form', tap: 'loadBoundForm(selectedProcessId)', nth: 0, total: 1, label: '重试加载表单',   dynamic: false },
]

function elem(t: Target): { startLine: number; endLine: number; text: string } {
  const hits = linesWith('@tap="' + t.tap + '"')
  expect(hits.length, t.name + ' @tap="' + t.tap + '" 出现次数').toBe(t.total)
  const anchor = hits[t.nth]
  expect(anchor, t.name + ' 第 ' + (t.nth + 1) + ' 处 @tap="' + t.tap + '"').toBeDefined()

  // 向上找到该标签的 <view 起始行。
  let startIdx = anchor.line - 1
  while (startIdx > 0 && !LINES[startIdx].includes('<view')) startIdx -= 1
  expect(LINES[startIdx], t.name + ' 必须能向上聚合到 <view 标签').toContain('<view')

  // 向下逐行聚合，直到开启标签真正闭合（引号内的 > 不算）。
  let joined = ''
  let endIdx = startIdx
  for (; endIdx < LINES.length && endIdx < startIdx + 40; endIdx++) {
    joined += (joined ? '\n' : '') + LINES[endIdx]
    if (openingTagEnd(joined, joined.indexOf('<view')) >= 0) break
  }
  expect(openingTagEnd(joined, joined.indexOf('<view')), t.name + ' 标签未闭合').toBeGreaterThanOrEqual(0)

  const startLine = startIdx + 1
  const endLine = endIdx
  const region = templateRegion()
  expect(startLine, t.name + ' 须落 template 区').toBeGreaterThanOrEqual(region.start)
  expect(endLine, t.name + ' 须落 template 区').toBeLessThanOrEqual(region.end)
  return { startLine, endLine, text: joined }
}

describe('R64 start.vue 四处伪按钮键盘可达契约', () => {
  it('① 四处伪按钮均补齐 role=button + tabindex=0 + aria-label(proc-item 动态含 p.name) + enter/space keydown', () => {
    TARGETS.forEach((t) => {
      const { text } = elem(t)
      expect(text, t.name + ' role=button').toContain('role="button"')
      expect(text, t.name + ' tabindex=0').toContain('tabindex="0"')
      if (t.dynamic) {
        expect(attr(text, ':aria-label'), t.name + ' 动态 label 须含 p.name').toContain('p.name')
      } else {
        expect(attr(text, 'aria-label'), t.name + ' 静态 label').toBe(t.label)
      }
      expect(attr(text, '@keydown.enter.prevent').length, t.name + ' 缺 enter').toBeGreaterThan(0)
      expect(attr(text, '@keydown.space.prevent').length, t.name + ' 缺 space').toBeGreaterThan(0)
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

  it('⑥ 三分区 role=region 恰 3 + style 段不含交互属性（三点实证 N/A）', () => {
    const stylePart = src.slice(src.indexOf('<style'))
    expect(stylePart.length, 'style 段非空').toBeGreaterThan(0)
    expect(countOccurrences(src, 'role="region"'), 'R38 三分区 role=region 恰 3').toBe(3)
    expect(src).toContain('aria-label="流程选择"')
    expect(src).toContain('aria-label="工作信息"')
    expect(src).toContain('aria-label="发起操作"')
    expect(stylePart).not.toContain('@keydown')
    expect(stylePart).not.toContain('role="button"')
  })
})
