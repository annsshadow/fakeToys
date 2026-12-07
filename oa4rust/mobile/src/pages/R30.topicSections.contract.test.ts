// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t110 / R30 行为级契约：topic.vue 正常态模板重组为
 * 「主题概要 → 回帖列表 → 回帖输入」三分区叙事。
 * 锚点严格相邻 + 双层四态链逐行相邻 + 交互真消费 + script/style sha256 逐字 + 守卫锚点。
 * 删分区/拆散双层链/交互旁路/script-style 篡改回退即变红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const P = resolve(import.meta.dirname, './bbs/topic.vue')
const src = readFileSync(P, 'utf8')

const A_OPEN = '<view class="subject" role="region" aria-label="主题概要">'
const B_OPEN = '<view class="reply-list" role="region" aria-label="回帖列表">'
const C_OPEN = '<view class="composer" role="region" aria-label="回帖输入">'
const PAGE_OPEN = '<view class="page ai-surface-gradient">'
const TPL_END = '</template>'

function between(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  const b = source.indexOf(end, a + start.length)
  expect(a, 'missing start anchor: ' + start).toBeGreaterThanOrEqual(0)
  expect(b, 'missing end anchor: ' + end).toBeGreaterThan(a)
  return source.slice(a, b)
}

const script = src.slice(0, src.indexOf('<template>'))
const style = src.slice(src.indexOf('<style'))
const tpl = between(src, '<template>', TPL_END)
const outerSlice = between(src, PAGE_OPEN, A_OPEN)
const subjectSlice = between(src, A_OPEN, B_OPEN)
const replySlice = between(src, B_OPEN, C_OPEN)
const composerSlice = between(src, C_OPEN, TPL_END)

function sha256(s: string): string {
  return createHash('sha256').update(s).digest('hex')
}

describe('t110 R30 论坛主题详情三分区行为契约', () => {
  it('三分区 role=region+aria-label 顺序主题概要→回帖列表→回帖输入，锚点切片严格归属', () => {
    const a = src.indexOf(A_OPEN)
    const b = src.indexOf(B_OPEN)
    const c = src.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b, '回帖列表区必须在主题概要区之后').toBeGreaterThan(a)
    expect(c, '回帖输入区必须在回帖列表区之后').toBeGreaterThan(b)
    expect((tpl.match(/role="region"/g) ?? []).length, 'role=region 恰好 3 个').toBe(3)
    expect((tpl.match(/aria-label="主题概要"/g) ?? []).length).toBe(1)
    expect((tpl.match(/aria-label="回帖列表"/g) ?? []).length).toBe(1)
    expect((tpl.match(/aria-label="回帖输入"/g) ?? []).length).toBe(1)
    expect(subjectSlice).toContain('titleOf(topic)')
    expect(subjectSlice).not.toContain('replies-head')
    expect(replySlice).toContain('replies-head')
    expect(replySlice).toContain('暂无回帖')
    expect(replySlice).not.toContain('composer-input')
    expect(composerSlice).toContain('composer-input')
    expect(composerSlice).not.toContain('replies-head')
  })

  it('主题概要区真消费：titleOf/creatorOf/timeOf/content 原样展示，非死控件', () => {
    expect(subjectSlice).toContain('class="subject-title"')
    expect(subjectSlice).toContain('{{ titleOf(topic) }}')
    expect(subjectSlice).toContain('class="subject-meta"')
    expect(subjectSlice).toContain('{{ creatorOf(topic) }}')
    expect(subjectSlice).toContain('{{ timeOf(topic) }}')
    expect(subjectSlice).toContain("typeof topic.content === 'string' && topic.content")
    expect(subjectSlice).toContain('class="subject-content"')
  })

  it('双层四态链严格逐行相邻：外层 loading→error→empty→正常态，回帖 error→error→empty→v-for，插 spacer 即红', () => {
    // 外层四态：4 空格顶层开标签行；正常态是 <template v-else>。
    const outerOpens = outerSlice.split('\n').filter((l: string) => /^    <[a-zA-Z]/.test(l))
    const oi = outerOpens.findIndex((l: string) => l.includes('v-if="loading"'))
    expect(oi, '缺外层 loading 骨架态').toBeGreaterThanOrEqual(0)
    expect(outerOpens[oi + 1], '外层 error 态未紧随 loading').toContain('v-else-if="!topic && loadError"')
    expect(outerOpens[oi + 2], '外层 empty 态未紧随 error').toContain('v-else-if="!topic"')
    expect(outerOpens[oi + 3], '外层正常态未紧随 empty').toContain('<template v-else>')
    // 回帖四态：6 空格顶层开标签行（wrapper 内原缩进层级）。
    const replyOpens = replySlice.split('\n').filter((l: string) => /^      <[a-zA-Z]/.test(l))
    const ri = replyOpens.findIndex((l: string) => l.includes('v-if="replies.length > 0 && loadError"'))
    expect(ri, '缺回帖 error-banner 态').toBeGreaterThanOrEqual(0)
    expect(replyOpens[ri + 1], '回帖 error tip 态未紧随 error-banner').toContain('v-else-if="replies.length === 0 && loadError"')
    expect(replyOpens[ri + 2], '回帖 empty 态未紧随 error tip').toContain('v-else-if="replies.length === 0"')
    expect(replyOpens[ri + 3], '回帖列表 v-for 未紧随 empty').toContain('v-for="(r, i) in replies"')
  })

  it('交互真消费：三处 retry @tap=load + composer input v-model=text @confirm=send + send 按钮 + 回帖内容', () => {
    expect((src.match(/@tap="load"/g) ?? []).length, 'retry @tap=load 恰好 3 处').toBe(3)
    expect((src.match(/class="retry-btn"/g) ?? []).length).toBe(3)
    expect(outerSlice).toContain('class="retry-btn"')
    expect(replySlice).toContain('class="error-banner"')
    expect(replySlice).toContain('{{ loadError }}')
    expect(replySlice).toContain('暂无回帖，来抢沙发')
    expect(replySlice).toContain('{{ r.content }}')
    expect(replySlice).toContain('{{ creatorOf(r) }}')
    expect(composerSlice).toContain('<input')
    expect(composerSlice).toContain('v-model="text"')
    expect(composerSlice).toContain('aria-label="回帖内容"')
    expect(composerSlice).toContain('@confirm="send"')
    expect(composerSlice).toContain('class="composer-send ai-brand-fill"')
    expect(composerSlice).toContain(':class="{ disabled: sending || !text.trim() }"')
    expect(composerSlice).toContain('@tap="send"')
  })

  it('script/style 逐字零改：sha256 与 HEAD 基线一致，业务锚点保留，script 不含 role=region', () => {
    expect(sha256(script), 'script 段被篡改').toBe('696f05552cb4e859b9bbaee9aed7269ff298f6c2b8dd1b19c2cfed7bbb7d9861')
    expect(sha256(style), 'style 段被篡改').toBe('06be5f57f8bb2ee615c9c2fe6aa00bd1ecf49056c105b046698e8458dd34b73f')
    expect(script).toContain('function titleOf(')
    expect(script).toContain('function creatorOf(')
    expect(script).toContain('function timeOf(')
    expect(script).toContain('function load(')
    expect(script).toContain('function send(')
    expect(script).toContain('subjectView')
    expect(script).toContain('replyList')
    expect(script).toContain('replyCreate')
    expect(script).not.toContain('role="region"')
  })

  it('守卫锚点：品牌令牌 / 页面渐变 / 无十六进制色 / style 无语义属性', () => {
    expect(tpl).toContain(PAGE_OPEN)
    expect(tpl).toContain('ai-brand-fill')
    expect(style).not.toContain('role="region"')
    expect(style).not.toContain('@tap')
    expect(src).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
  })
})
