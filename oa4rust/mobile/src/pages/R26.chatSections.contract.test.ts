// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t98 / R26 行为级契约：chat.vue 模板重组为
 * 「会话信息 → 消息记录 → 消息输入」三分区叙事。
 * 锚点切片 + 四态互斥链严格相邻 + 交互真消费 + script/style sha256 逐字 + 守卫锚点。
 * 删分区/拆散四态链/交互旁路/script-style 篡改回退即变红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const P = resolve(import.meta.dirname, './chat/chat.vue')
const src = readFileSync(P, 'utf8')

const A_OPEN = '<view class="head ai-brand-fill" role="region" aria-label="会话信息">'
const B_OPEN = '<scroll-view class="body" role="region" aria-label="消息记录"'
const C_OPEN = '<view class="composer" role="region" aria-label="消息输入">'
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
const infoSlice = between(src, A_OPEN, B_OPEN)
const msgSlice = between(src, B_OPEN, C_OPEN)
const composerSlice = between(src, C_OPEN, TPL_END)

function sha256(s: string): string {
  return createHash('sha256').update(s).digest('hex')
}

describe('t98 R26 聊天页三分区行为契约', () => {
  it('三分区 role=region+aria-label 顺序会话信息→消息记录→消息输入，锚点切片严格归属', () => {
    const a = tpl.indexOf(A_OPEN)
    const b = tpl.indexOf(B_OPEN)
    const c = tpl.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b, '消息记录区必须在会话信息区之后').toBeGreaterThan(a)
    expect(c, '消息输入区必须在消息记录区之后').toBeGreaterThan(b)
    expect((tpl.match(/role="region"/g) ?? []).length, 'role=region 恰好 3 个').toBe(3)
    expect((tpl.match(/aria-label="会话信息"/g) ?? []).length).toBe(1)
    expect((tpl.match(/aria-label="消息记录"/g) ?? []).length).toBe(1)
    expect((tpl.match(/aria-label="消息输入"/g) ?? []).length).toBe(1)
    // 锚点切片严格归属：offline-banner 落会话信息段，new-msg 落消息记录段
    expect(infoSlice).toContain('offline-banner')
    expect(infoSlice).not.toContain('class="body"')
    expect(msgSlice).toContain('new-msg')
    expect(msgSlice).not.toContain('class="composer"')
    expect(composerSlice).toContain('class="input"')
  })

  it('会话信息区真消费：标题 + offline-banner + NETWORK_OFFLINE_TEXT', () => {
    expect(infoSlice).toContain('{{ title }}')
    expect(infoSlice).toContain('v-if="networkOffline"')
    expect(infoSlice).toContain('class="offline-banner"')
    expect(infoSlice).toContain('{{ NETWORK_OFFLINE_TEXT }}')
    expect(script).toContain("const title = ref('会话')")
  })

  it('消息记录区四态互斥链严格相邻且真消费，插 spacer 拆链即红', () => {
    // 四态为多行块，取顶层开标签行（6 空格缩进）序列，与 R23/R24b 同构。
    const lines = msgSlice.split('\n')
    const openings = lines.filter((l: string) => /^      <[a-zA-Z]/.test(l))
    const loadingIdx = openings.findIndex((l: string) => l.includes('v-if="loading"'))
    expect(loadingIdx, '缺 loading 骨架态').toBeGreaterThanOrEqual(0)
    expect(openings[loadingIdx + 1], 'error 态未紧随 loading').toContain('v-else-if="msgs.length === 0 && historyError"')
    expect(openings[loadingIdx + 2], 'empty 态未紧随 error').toContain('v-else-if="msgs.length === 0"')
    expect(openings[loadingIdx + 3], '正常态未紧随 empty').toContain('v-else>')
    // 链上元素真消费（按名，禁位置拆分）
    expect(msgSlice).toContain('ai-skeleton-list')
    expect(msgSlice).toContain('{{ historyError }}')
    expect((msgSlice.match(/@tap="loadHistory"/g) ?? []).length).toBeGreaterThanOrEqual(1)
    expect((msgSlice.match(/@tap="loadOlder"/g) ?? []).length).toBeGreaterThanOrEqual(2)
    expect(msgSlice).toContain('v-else-if="loadingOlder"')
    expect(msgSlice).toContain('v-else-if="historyHasMore"')
    expect(msgSlice).toContain('class="load-older"')
    expect(msgSlice).toContain('class="tip tip-end"')
    expect(msgSlice).toContain('v-for="m in msgs"')
    expect(msgSlice).toContain('{{ m.content }}')
    expect(msgSlice).toContain('id="chat-bottom"')
    expect(msgSlice).toContain('@tap="scrollToLatest"')
    expect(msgSlice).not.toContain('m[0]')
    expect(msgSlice).not.toContain('.split(')
  })

  it('消息输入区真消费：input v-model=text @confirm=send + send button 原样', () => {
    expect(composerSlice).toContain('<input v-model="text"')
    expect(composerSlice).toContain('@confirm="send"')
    expect(composerSlice).toContain('aria-label="消息内容"')
    expect(composerSlice).toContain('<button class="send"')
    expect(composerSlice).toContain(':disabled="sending || !text.trim()"')
    expect(composerSlice).toContain('@tap="send"')
  })

  it('script/style 逐字零改：sha256 与 HEAD 基线一致，业务锚点保留', () => {
    expect(sha256(script), 'script 段被篡改').toBe('7df498f2249a647a6f650c394915d1fba9ba6ebc0f0fef575706521fd1a854d2')
    expect(sha256(style), 'style 段被篡改').toBe('7a7f32d740c5d31ff48f348728190c44286001b62112830d1637e8b919ef61db')
    expect(script).toContain('async function loadHistory()')
    expect(script).toContain('async function loadOlder()')
    expect(script).toContain('async function send()')
    expect(script).toContain('if (!messageWasSent(resp))')
    expect(script).toContain('afterMessagesChanged(1)')
    expect(script).not.toContain('role="region"')
  })

  it('守卫锚点：品牌令牌 / 原生 button / 无十六进制色 / style 无语义属性', () => {
    expect(tpl).toContain('class="chat ai-surface-gradient"')
    expect(tpl).toContain('class="head ai-brand-fill"')
    expect(tpl).toContain('<button class="send"')
    expect(style).not.toContain('role="region"')
    expect(style).not.toContain('@tap')
    expect(src).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
  })
})