// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t104 / R28 行为级契约：search.vue 模板重组为
 * 「搜索条件 → 检索状态 → 检索结果」三分区叙事。
 * 锚点切片 + 三态互斥链严格相邻 + 交互真消费 + script/style sha256 逐字 + 守卫锚点。
 * 删分区/拆散三态链/交互旁路/script-style 篡改回退即变红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const P = resolve(import.meta.dirname, './search/search.vue')
const src = readFileSync(P, 'utf8')

const A_OPEN = '<view class="searchbar" role="region" aria-label="搜索条件">'
const B_OPEN = '<view class="status-section" role="region" aria-label="检索状态">'
const C_OPEN = '<view class="result-section" role="region" aria-label="检索结果">'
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
const condSlice = between(src, A_OPEN, B_OPEN)
const statusSlice = between(src, B_OPEN, C_OPEN)
const resultSlice = between(src, C_OPEN, TPL_END)

function sha256(s: string): string {
  return createHash('sha256').update(s).digest('hex')
}

describe('t104 R28 搜索页三分区行为契约', () => {
  it('三分区 role=region+aria-label 顺序搜索条件→检索状态→检索结果，锚点切片严格归属', () => {
    const a = tpl.indexOf(A_OPEN)
    const b = tpl.indexOf(B_OPEN)
    const c = tpl.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b, '检索状态区必须在搜索条件区之后').toBeGreaterThan(a)
    expect(c, '检索结果区必须在检索状态区之后').toBeGreaterThan(b)
    expect((tpl.match(/role="region"/g) ?? []).length, 'role=region 恰好 3 个').toBe(3)
    expect((tpl.match(/aria-label="搜索条件"/g) ?? []).length).toBe(1)
    expect((tpl.match(/aria-label="检索状态"/g) ?? []).length).toBe(1)
    expect((tpl.match(/aria-label="检索结果"/g) ?? []).length).toBe(1)
    expect(condSlice).toContain('v-model="keyword"')
    expect(condSlice).not.toContain('v-if="loading"')
    expect(statusSlice).toContain('未找到结果')
    expect(statusSlice).not.toContain('class="card"')
    expect(resultSlice).toContain('class="card"')
    expect(resultSlice).not.toContain('v-if="loading"')
  })

  it('搜索条件区真消费：input v-model=keyword @confirm + button :disabled @tap=doSearch', () => {
    expect(condSlice).toContain('<input')
    expect(condSlice).toContain('v-model="keyword"')
    expect(condSlice).toContain('aria-label="搜索关键词"')
    expect(condSlice).toContain('@confirm="doSearch"')
    expect(condSlice).toContain('<button class="btn ai-brand-fill"')
    expect(condSlice).toContain(':disabled="loading"')
    expect(condSlice).toContain('@tap="doSearch"')
    expect(script).toContain('async function doSearch()')
  })

  it('检索状态区三态互斥链严格相邻且真消费，插 spacer 拆链即红', () => {
    // 三态为多行块，取顶层开标签行（4 空格缩进）序列，与 R23/R24b/R26 同构。
    const lines = statusSlice.split('\n')
    const openings = lines.filter((l: string) => /^    <[a-zA-Z]/.test(l))
    const loadingIdx = openings.findIndex((l: string) => l.includes('v-if="loading"'))
    expect(loadingIdx, '缺 loading 骨架态').toBeGreaterThanOrEqual(0)
    expect(openings[loadingIdx + 1], 'error 态未紧随 loading').toContain('v-else-if="rows.length === 0 && searchError"')
    expect(openings[loadingIdx + 2], 'empty 态未紧随 error').toContain('v-else-if="searched && rows.length === 0"')
    expect(statusSlice).toContain('ai-skeleton-list')
    expect(statusSlice).toContain('{{ searchError }}')
    expect(statusSlice).toContain('未找到结果')
    expect((statusSlice.match(/@tap="doSearch"/g) ?? []).length).toBeGreaterThanOrEqual(1)
    expect(statusSlice).toContain('class="retry-btn"')
  })

  it('检索结果区真消费：error-banner + retry + v-for card @tap=openRow(r) + 论坛 card-go', () => {
    expect(resultSlice).toContain('class="error-banner"')
    expect(resultSlice).toContain('{{ searchError }}')
    expect(resultSlice).toContain('class="retry-btn"')
    expect(resultSlice).toContain('@tap="doSearch"')
    expect(resultSlice).toContain('v-for="(r, i) in rows"')
    expect(resultSlice).toContain('class="card"')
    expect(resultSlice).toContain('@tap="openRow(r)"')
    expect(resultSlice).toContain('{{ titleOf(r) }}')
    expect(resultSlice).toContain('{{ descOf(r) }}')
    expect(resultSlice).toContain("r._from === '论坛' && r.id")
    expect(resultSlice).toContain('class="card-go"')
    expect(script).toContain('/pages/bbs/topic?id=')
  })

  it('script/style 逐字零改：sha256 与 HEAD 基线一致，业务锚点保留', () => {
    expect(sha256(script), 'script 段被篡改').toBe('75448cd30080837740e7281ac4df9ade710d3868a0da8acbf8038fa19ec87db6')
    expect(sha256(style), 'style 段被篡改').toBe('379ded5910494be89404a9fc0a78b2712751b34599ead54c46283899301cba8a')
    expect(script).toContain('searchApi.global(')
    expect(script).toContain('searchApi.bbsSubject(')
    expect(script).toContain('if (!failed.length || out.length > 0) rows.value = out')
    expect(script).not.toContain('role="region"')
  })

  it('守卫锚点：品牌令牌 / 原生 button / 无十六进制色 / style 无语义属性', () => {
    expect(tpl).toContain('class="page ai-surface-gradient"')
    expect(tpl).toContain('class="btn ai-brand-fill"')
    expect(tpl).toContain('<button')
    expect(style).not.toContain('role="region"')
    expect(style).not.toContain('@tap')
    expect(src).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
  })
})
