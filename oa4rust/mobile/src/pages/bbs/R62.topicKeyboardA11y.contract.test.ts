// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R62 RED→GREEN 契约：topic.vue 三处 retry-btn 键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * :89/:102/:106 三处 <view class="retry-btn" @tap="load">重试</view>（帖子详情双层错误态唯一恢复入口）
 * 各补 role=button + tabindex=0 + aria-label="重试加载" + @keydown.enter.prevent="load"/@keydown.space.prevent="load"
 * 逐字复用 @tap=load；@tap 原行为零改、无新增独立 handler。
 * 行为级活断言：按行定位 + attr() 逐字比对 @tap/@keydown handler 一致，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * script/style 分段 SHA256 逐字锁死 HEAD==WT（与 R30 守卫逐字一致），纯 template 属性补充零越界。
 * 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动，禁硬凑端点链路。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'topic.vue'), 'utf8')
const LINES = src.split('\n')
const sha256 = (s: string): string => createHash('sha256').update(s, 'utf8').digest('hex')

const SCRIPT_SHA = '696f05552cb4e859b9bbaee9aed7269ff298f6c2b8dd1b19c2cfed7bbb7d9861'
const STYLE_SHA = '06be5f57f8bb2ee615c9c2fe6aa00bd1ecf49056c105b046698e8458dd34b73f'

function linesWith(needle: string): { line: number; text: string }[] {
  return LINES.map((text, i) => ({ line: i + 1, text })).filter((x) => x.text.includes(needle))
}
function lineWith(needle: string): { line: number; text: string } {
  const hit = linesWith(needle)[0]
  expect(hit, '缺少锚点: ' + needle).toBeDefined()
  return hit
}
function attr(line: string, name: string): string {
  const key = name + '="'
  const i = line.indexOf(key)
  if (i < 0) return ''
  const s = i + key.length
  return line.slice(s, line.indexOf('"', s))
}
function a11yAttrs(text: string): void {
  expect(text).toContain('role="button"')
  expect(text).toContain('tabindex="0"')
  expect(text).toContain('aria-label="重试加载"')
  expect(text).toContain('@keydown.enter.prevent=')
  expect(text).toContain('@keydown.space.prevent=')
}
function three(): { line: number; text: string }[] {
  const hits = linesWith('class="retry-btn"')
  expect(hits.length, 'retry-btn 恰 3 处').toBe(3)
  return hits
}

describe('R62 topic 页三处 retry-btn 键盘可达契约', () => {
  it('① 三处 retry-btn 均补齐 role=button + tabindex=0 + aria-label=重试加载 + enter/space keydown', () => {
    const hits = three()
    hits.forEach((hit) => {
      a11yAttrs(hit.text)
      expect(hit.text, 'L' + hit.line + ' 文案仍为重试').toContain('>重试</view>')
      expect(hit.line, 'L' + hit.line + ' 须落 template 区 81-122').toBeGreaterThan(80)
      expect(hit.line, 'L' + hit.line + ' 须落 template 区 81-122').toBeLessThan(123)
    })
    expect(hits.map((h) => h.line)).toEqual([89, 102, 106])
  })

  it('② 三处 @tap=load 原行为逐字保留（双层错误态恢复入口）', () => {
    expect(linesWith('@tap="load"').length, '@tap=load 恰好 3 处').toBe(3)
    three().forEach((hit) => {
      expect(attr(hit.text, '@tap'), 'L' + hit.line + ' @tap 原 handler').toBe('load')
    })
    const outer = linesWith('class="tip tip-error"').map((h) => h.line)
    expect(outer, '外层错误 tip 保留').toContain(87)
    expect(linesWith('class="error-banner"').length, '内层 error-banner 保留').toBe(1)
  })

  it('③ 行为级活断言：三处 keydown 与 @tap 逐字复用同一 handler（决定性核心）', () => {
    three().forEach((hit) => {
      const tap = attr(hit.text, '@tap')
      const enter = attr(hit.text, '@keydown.enter.prevent')
      const space = attr(hit.text, '@keydown.space.prevent')
      expect(tap, 'L' + hit.line + ' @tap 缺失').toBe('load')
      expect(enter, 'L' + hit.line + ' enter 必须复用 @tap handler').toBe(tap)
      expect(space, 'L' + hit.line + ' space 必须复用 @tap handler').toBe(tap)
    })
  })

  it('④ 无新增独立 handler：全页 keydown 行恰 3，取值仅 load，composer-send 未误改', () => {
    const kd = linesWith('@keydown')
    expect(kd.length, '全页 keydown 行恰 3').toBe(3)
    kd.forEach(({ text, line }) => {
      expect(attr(text, '@keydown.enter.prevent'), 'L' + line + ' enter 须为 load').toBe('load')
      expect(attr(text, '@keydown.space.prevent'), 'L' + line + ' space 须为 load').toBe('load')
    })
    expect(src).not.toContain('function noop')
    const send = lineWith('class="composer-send ai-brand-fill"')
    expect(send.text, 'composer-send 不新增键盘属性以免误触写操作').not.toContain('@keydown')
    expect(send.text).toContain('@tap="send"')
  })

  it('⑤ script 幂等守卫零改：load() loading 守卫 + finally 复位 + 业务链锚点', () => {
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    expect(scriptPart).toContain('async function load()')
    expect(scriptPart).toContain('loading.value = true')
    expect(scriptPart).toContain('finally')
    expect(scriptPart).toContain('loading.value = false')
    expect(scriptPart).toContain('bbsApi.subjectView(topicId.value)')
    expect(scriptPart).toContain('bbsApi.replyList(topicId.value)')
    expect(scriptPart).not.toContain('role="button"')
  })

  it('⑥ script/style SHA256 HEAD==WT 逐字零改 + R30 三分区守卫保留（三点实证 N/A）', () => {
    const scriptPart = src.slice(0, src.indexOf('<template>'))
    const stylePart = src.slice(src.indexOf('<style'))
    expect(sha256(scriptPart), 'script 段被篡改').toBe(SCRIPT_SHA)
    expect(sha256(stylePart), 'style 段被篡改').toBe(STYLE_SHA)
    expect((src.match(/role="region"/g) ?? []).length, 'R30 三分区 role=region 恰 3').toBe(3)
    expect(src).toContain('aria-label="主题概要"')
    expect(src).toContain('aria-label="回帖列表"')
    expect(src).toContain('aria-label="回帖输入"')
    expect(stylePart).not.toContain('@keydown')
    expect(stylePart).not.toContain('role="button"')
  })
})
