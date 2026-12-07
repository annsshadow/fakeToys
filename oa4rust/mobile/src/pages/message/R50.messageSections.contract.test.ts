// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './message.vue')
const SRC = readFileSync(P, 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

const HEAD_SCRIPT = 'f8623f5be92112be2def37e3b64638ceea5e99ae17dbe70d4dea9787f0f044a0'
const HEAD_STYLE = '518371acda25f2d46ebcf93ae962b580eca8eb5b6348fcf5a44d2468558f3656'

const A_OPEN = '<view class="message-overview" role="region" aria-label="会话概览">'
const B_OPEN = '<view class="message-status" role="region" aria-label="会话状态">'
const C_OPEN = '<view v-else class="list" role="region" aria-label="会话列表">'
const TPL_END = '</template>'

function between(src: string, start: string, end: string): string {
  const a = src.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = src.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return src.slice(a + start.length, b)
}

const overviewSlice = between(SRC, A_OPEN, B_OPEN)
const statusSlice = between(SRC, B_OPEN, C_OPEN)
const listSlice = between(SRC, C_OPEN, TPL_END)
const script = SRC.slice(0, SRC.indexOf('<template>'))
const style = SRC.slice(SRC.indexOf('<style scoped>'))

describe('R50 message.vue 三分区 IA 行为契约', () => {
  it('①三分区 role=region 顺序与切片归属', () => {
    expect(SRC.match(/role="region"/g)?.length ?? 0).toBe(3)
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(SRC.match(/aria-label="会话概览"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="会话状态"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="会话列表"/g)?.length ?? 0).toBe(1)
    expect(overviewSlice).toContain('v-if="networkOffline"')
    expect(overviewSlice).toContain('NETWORK_OFFLINE_TEXT')
    expect(overviewSlice).not.toContain('v-if="loading && !loaded"')
    expect(statusSlice).toContain('v-if="loading && !loaded"')
    expect(statusSlice).toContain('暂无会话')
    expect(statusSlice).not.toContain('v-for="(row, i) in rows"')
    expect(listSlice).toContain('error-banner')
    expect(listSlice).toContain('v-for="(row, i) in rows"')
    expect(listSlice).toContain('openConversation(row)')
    expect(listSlice).not.toContain('v-if="loading && !loaded"')
  })

  it('②四态互斥链严格逐行相邻且锚点不脱链', () => {
    const chainSrc = SRC.slice(SRC.indexOf(B_OPEN) + B_OPEN.length, SRC.indexOf(TPL_END))
    const openings = chainSrc.split('\n').filter((l) => /^    <[a-zA-Z]/.test(l))
    expect(openings.length, 'B区顶层元素应恰好4个四态分支').toBe(4)
    expect(openings[0], 'loading 必须是B区首个顶层元素').toContain('v-if="loading && !loaded"')
    expect(openings[1], 'error 必须紧随 loading').toContain('v-else-if="rows.length === 0 && loadError"')
    expect(openings[2], 'empty 必须紧随 error').toContain('v-else-if="rows.length === 0"')
    expect(openings[3], 'list 必须紧随 empty').toContain('v-else class="list"')
    expect(SRC.split('v-else class="list" role="region" aria-label="会话列表"').length - 1).toBe(1)
  })

  it('③交互真消费与键盘 a11y 锚点保留', () => {
    const retry = 'class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="load" @keydown.enter="load" @keydown.space.prevent="load"'
    expect(SRC.split(retry).length - 1, '完整retry-btn须恰好2个').toBe(2)
    expect((SRC.match(/class="retry-btn"/g) ?? []).length, 'retry-btn总数须恰好2个禁新增').toBe(2)
    expect(SRC).toContain('class="empty-guide-link" role="button" tabindex="0" aria-label="刷新会话" @tap="load" @keydown.enter="load" @keydown.space.prevent="load"')
    expect(SRC).toContain(':aria-label="conversationTitle(row)" @tap="openConversation(row)" @keydown.enter="openConversation(row)" @keydown.space.prevent="openConversation(row)"')
    for (const h of ['async function load()', 'function openConversation(row', 'function conversationTitle(row', 'function isRawConversationName', 'const seq = ++loadSeq', 'if (seq !== loadSeq) return', 'onShow(async () => {']) expect(script).toContain(h)
    expect(/\bhref="#"/.test(SRC)).toBe(false)
    expect(/\.split\(['"`] · /.test(SRC)).toBe(false)
  })

  it('④script/style sha256 与 HEAD 基线一致', () => {
    expect(sha256(script)).toBe(HEAD_SCRIPT)
    expect(sha256(style)).toBe(HEAD_STYLE)
    expect(script).not.toContain('role="region"')
    expect(style).not.toContain('role="region"')
  })

  it('⑤守卫锚点保留、样式零改、职责边界', () => {
    expect(SRC).toContain('class="page ai-surface-gradient"')
    expect(SRC).toContain('class="offline-banner ai-brand-fill"')
    expect(SRC).toContain('class="o2-skeleton skeleton-row"')
    expect(SRC).toContain('loadConversations(() => messageApi.conversationList(), rows.value)')
    expect(style).not.toContain('@tap')
    expect(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/.test(style)).toBe(false)
    expect(SRC).not.toContain('<input')
    expect(SRC).not.toContain('<checkbox')
  })

  it('⑥四态链运行时真值表：任意数据组合恰好渲染唯一分支', () => {
    const chainSrc = SRC.slice(SRC.indexOf(B_OPEN) + B_OPEN.length, SRC.indexOf(TPL_END))
    const branchLines = chainSrc.split('\n').filter((l) => /^    <[a-zA-Z]/.test(l))
    expect(branchLines.length, 'B区顶层元素必须恰好4个').toBe(4)
    const branches = branchLines.map((l) => {
      const m = l.match(/<view\s+(v-else-if|v-if|v-else)(?:="([^"]*)")?/)
      if (!m) throw new Error('unparseable branch: ' + l)
      return { kind: m[1], cond: m[2] ?? '' }
    })
    expect(branches.map((b) => b.kind)).toEqual(['v-if', 'v-else-if', 'v-else-if', 'v-else'])
    const render = (ctx: Record<string, unknown>): number[] => {
      const chains: { kind: string; cond: string; idx: number }[][] = []
      branches.forEach((b, idx) => {
        if (b.kind === 'v-if') chains.push([{ ...b, idx }])
        else chains[chains.length - 1].push({ ...b, idx })
      })
      const hit: number[] = []
      for (const chain of chains) {
        let chainHit = false
        for (const b of chain) {
          if (b.kind === 'v-else') {
            if (!chainHit) { hit.push(b.idx); chainHit = true }
            break
          }
          const fn = new Function('loading', 'loaded', 'rows', 'loadError', 'return (' + b.cond + ')')
          if (fn(ctx.loading, ctx.loaded, ctx.rows, ctx.loadError)) { hit.push(b.idx); chainHit = true; break }
        }
      }
      return hit
    }
    expect(render({ loading: true, loaded: false, rows: [], loadError: '' })).toEqual([0])
    expect(render({ loading: false, loaded: true, rows: [], loadError: '网络错误' })).toEqual([1])
    expect(render({ loading: false, loaded: true, rows: [], loadError: '' })).toEqual([2])
    expect(render({ loading: false, loaded: true, rows: [{ title: '会话甲' }], loadError: '' })).toEqual([3])
  })
})
