// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R66 RED→GREEN 契约：mine.vue:142 收藏入口伪按钮键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * :142 <view class="card entry-card" @tap="goCollect"> 补 role=button + tabindex=0 +
 * aria-label="我的收藏" + @keydown.enter.prevent/.space.prevent 逐字复用原 @tap=goCollect。
 * @tap 原样零改、同页 :188/:197 已补范式不动、script/style 逐字零改。
 * 行为级活断言：attr() 逐字比对 @tap/@keydown handler 一致，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * 三点实证 N/A：纯前端键盘可达，零端点/字段/权限/id 域改动；goCollect 纯 navigateTo 幂等，
 * 目标页 pages/collect/collect 在 pages.json 真注册（禁硬凑端点链路）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'mine.vue'), 'utf8')
const pagesJson = readFileSync(resolve(import.meta.dirname, '../../pages.json'), 'utf8')
const LINES = src.split('\n')
// t83 在档案区新增了编辑资料表单，template 不再是固定行号：用锚点推导区间，避免行号漂移误判。
const TPL_START = src.slice(0, src.indexOf('<template>')).split('\n').length
const TPL_END = src.slice(0, src.indexOf('</template>')).split('\n').length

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
function countOccurrences(s: string, needle: string): number {
  let n = 0, i = 0
  while ((i = s.indexOf(needle, i)) >= 0) { n++; i += needle.length }
  return n
}
function targetLine(): { line: number; text: string } {
  const hits = linesWith('@tap="goCollect"')
  expect(hits.length, 'mine.vue 内 @tap="goCollect" 须恰 1 处').toBe(1)
  return hits[0]
}

describe('R66 mine.vue 收藏入口键盘可达契约', () => {
  it('① :142 补 role=button + tabindex=0 + aria-label=我的收藏 + enter/space keydown，落 template 区', () => {
    const { line, text } = targetLine()
    expect(line, '目标落 template 区').toBeGreaterThanOrEqual(TPL_START)
    expect(line, '目标落 template 区').toBeLessThanOrEqual(TPL_END)
    expect(text, 'role=button').toContain('role="button"')
    expect(text, 'tabindex=0').toContain('tabindex="0"')
    expect(attr(text, 'aria-label'), 'aria-label 静态=我的收藏').toBe('我的收藏')
    expect(attr(text, '@keydown.enter.prevent').length, '缺 enter').toBeGreaterThan(0)
    expect(attr(text, '@keydown.space.prevent').length, '缺 space').toBeGreaterThan(0)
  })

  it('② @tap="goCollect" 原 handler 逐字保留 + 入口子文本未改', () => {
    const { text } = targetLine()
    expect(attr(text, '@tap'), '@tap 原 handler 须逐字保留').toBe('goCollect')
    expect(LINES.some((x) => x.includes('<text class="entry-k">我的收藏</text>'))).toBe(true)
  })

  it('③ 决定性：enter/space keydown handler 逐字 === @tap handler', () => {
    const { text } = targetLine()
    const tap = attr(text, '@tap')
    expect(attr(text, '@keydown.enter.prevent'), 'enter 须复用 @tap').toBe(tap)
    expect(attr(text, '@keydown.space.prevent'), 'space 须复用 @tap').toBe(tap)
  })

  it('④ 全页 keydown 行数精确 8（原 5 处范式 + t83 编辑资料入口 + t91 消息中心入口 + t110 草稿箱入口）', () => {
    expect(linesWith('@keydown').length, 'keydown 行数应=8').toBe(8)
    const profile = linesWith('@tap="toggleProfileEdit"')[0]
    expect(profile?.text, 't83 编辑资料入口 enter 范式').toContain('@keydown.enter="toggleProfileEdit"')
    expect(profile?.text, 't83 编辑资料入口 space 范式').toContain('@keydown.space.prevent="toggleProfileEdit"')
    const messages = linesWith('@tap="goMessages"')[0]
    expect(messages?.text, 't91 消息中心入口 enter 范式').toContain('@keydown.enter.prevent="goMessages"')
    expect(messages?.text, 't91 消息中心入口 space 范式').toContain('@keydown.space.prevent="goMessages"')
    const drafts = linesWith('@tap="goDrafts"')[0]
    expect(drafts?.text, 't110 草稿箱入口 enter 范式').toContain('@keydown.enter.prevent="goDrafts"')
    expect(drafts?.text, 't110 草稿箱入口 space 范式').toContain('@keydown.space.prevent="goDrafts"')
    const theme = linesWith('@tap="toggleTheme"')[0]
    expect(theme?.text, ':188 主题范式未误改').toContain('@keydown.enter="toggleTheme"')
    expect(theme?.text, ':188 主题范式未误改').toContain('@keydown.space.prevent="toggleTheme"')
    const overview = linesWith('@tap="overviewOpen = !overviewOpen"')[0]
    expect(overview?.text, ':197 概览范式未误改').toContain('@keydown.enter="overviewOpen = !overviewOpen"')
    expect(overview?.text, ':197 概览范式未误改').toContain('@keydown.space.prevent="overviewOpen = !overviewOpen"')
  })

  it('⑤ script/style 业务语义锚点 + role=region 结构 + goCollect 幂等只读锚点（替代逐字 SHA 锁）', () => {
    const tpl = src.indexOf('<template>')
    expect(countOccurrences(src, 'role="region"'), 'role=region 结构分区保留').toBeGreaterThanOrEqual(3)
    const script = src.slice(0, tpl)
    expect(script, 'goCollect 定义').toContain('function goCollect() {')
    expect(script, 'goCollect 纯 navigateTo 幂等').toContain("uni.navigateTo({ url: '/pages/collect/collect' })")
  })

  it('⑥ R12 守卫兼容 + 目标页 pages.json 真注册（三点实证 N/A 诚实）', () => {
    expect(src, 'R12:57 @tap=goCollect 保留').toContain('@tap="goCollect"')
    expect(pagesJson, 'pages.json 注册 collect 页').toContain('pages/collect/collect')
    const script = src.slice(0, src.indexOf('<template>'))
    const fn = script.slice(script.indexOf('function goCollect() {'))
    const body = fn.slice(0, fn.indexOf('\n}'))
    expect(body, 'goCollect 无 API 无写').not.toMatch(/\b(fetch|axios|request|\.post|\.put|\.delete|\.api)\b/i)
  })
})