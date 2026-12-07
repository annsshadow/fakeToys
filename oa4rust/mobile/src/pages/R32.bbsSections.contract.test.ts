// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './bbs/bbs.vue')
const SRC = readFileSync(P, 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

const HEAD_SCRIPT = '72c100cebeff9999bbdd809316c5732ec0d57d19d54c711a8b25aebef3d44737'
const HEAD_STYLE = '43d18de804b52462852b741b2ce0fe2236851aa8c4f7d22759e217d582bb9c04'

const A_OPEN = '<view class="toolbar" role="region" aria-label="论坛操作">'
const B_OPEN = '<view class="topic-sections" role="region" aria-label="主题状态">'
const C_OPEN = '<view v-else class="topic-list" role="region" aria-label="主题列表">'
const TPL_END = '</template>'

function between(src: string, start: string, end: string): string {
  const a = src.indexOf(start)
  if (a < 0) throw new Error('missing start anchor: ' + start)
  const b = src.indexOf(end, a + start.length)
  if (b < 0) throw new Error('missing end anchor: ' + end)
  return src.slice(a + start.length, b)
}

const toolbarSlice = between(SRC, A_OPEN, B_OPEN)
const statusSlice = between(SRC, B_OPEN, C_OPEN)
const listSlice = between(SRC, C_OPEN, TPL_END)
const script = SRC.slice(0, SRC.indexOf('<template>'))
const style = SRC.slice(SRC.indexOf('<style'))

describe('R32 bbs.vue 三分区 IA 行为契约', () => {
  it('①三分区 role=region 顺序与切片归属', () => {
    expect(SRC.match(/role="region"/g)?.length ?? 0).toBe(3)
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(SRC.match(/aria-label="论坛操作"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="主题状态"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="主题列表"/g)?.length ?? 0).toBe(1)
    expect(toolbarSlice).toContain('class="toolbar-title"')
    expect(toolbarSlice).toContain('发帖')
    expect(toolbarSlice).not.toContain('v-if="loading')
    expect(statusSlice).toContain('v-if="loading && !loaded"')
    expect(statusSlice).toContain('论坛暂无主题')
    expect(statusSlice).not.toContain('v-for="(row, i) in rows"')
    expect(listSlice).toContain('class="error-banner"')
    expect(listSlice).toContain('v-for="(row, i) in rows"')
    expect(listSlice).not.toContain('v-if="loading')
  })

  it('②论坛操作区真消费发帖按钮', () => {
    expect(SRC).toContain('class="new-btn ai-brand-fill" role="button" tabindex="0" aria-label="发帖" @tap="newTopic" @keydown.enter="newTopic" @keydown.space.prevent="newTopic"')
    expect(SRC).toContain('function newTopic()')
    expect(SRC).toContain("uni.navigateTo({ url: '/pages/bbs/new' })")
  })

  it('③四态互斥链严格逐行相邻', () => {
    const chainSrc = SRC.slice(SRC.indexOf(B_OPEN) + B_OPEN.length, SRC.indexOf(TPL_END))
    const openings = chainSrc.split('\n').filter((l) => /^    <[a-zA-Z]/.test(l))
    const loadingIdx = openings.findIndex((l) => l.includes('v-if="loading && !loaded"'))
    expect(loadingIdx, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(openings[loadingIdx + 1], 'error 态未紧随 loading').toContain('v-else-if="rows.length === 0 && bbsError"')
    expect(openings[loadingIdx + 2], 'empty 态未紧随 error').toContain('v-else-if="rows.length === 0"')
    expect(openings[loadingIdx + 3], 'topic-list 未紧随 empty').toContain('v-else class="topic-list"')
  })

  it('④主题状态与列表区真消费与伪按钮a11y保留', () => {
    expect(SRC.match(/class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="load" @keydown.enter="load" @keydown.space.prevent="load"/g)?.length ?? 0).toBe(2)
    expect(SRC).toContain('class="topic o2-list-item" role="button" tabindex="0"')
    expect(SRC).toContain('@tap="openTopic(row)" @keydown.enter="openTopic(row)" @keydown.space.prevent="openTopic(row)"')
    expect(SRC).toContain('titleOf(row) + ')
    expect(SRC).toContain('{{ titleOf(row) }}')
    expect(SRC).toContain('{{ excerptOf(row) }}')
    expect(SRC).toContain('{{ creatorOf(row) }} · {{ timeOf(row) }}')
    expect(SRC).toContain('{{ bbsError }}')
    expect(statusSlice).toContain('retry-btn')
    expect(listSlice).toContain('retry-btn')
  })

  it('⑤script/style sha256 与 HEAD 基线一致', () => {
    expect(sha256(script)).toBe(HEAD_SCRIPT)
    expect(sha256(style)).toBe(HEAD_STYLE)
    expect(script).not.toContain('role="region"')
    expect(SRC).toContain('function openTopic(row: Record<string, unknown>)')
    expect(SRC).toContain('async function load()')
  })

  it('⑥守卫锚点保留且样式零改', () => {
    expect(SRC).toContain('class="page ai-surface-gradient"')
    expect(SRC).toContain('class="new-btn ai-brand-fill"')
    expect(style).not.toContain('role="region"')
    expect(style).not.toContain('@tap')
    expect(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/.test(style)).toBe(false)
  })
})
