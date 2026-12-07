// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t90 / R24 行为级契约：browse.vue 从平铺重组为
 * 「浏览筛选（三页签） → 只读列表（四态+card） → 详情（detailLoading/detail 卡）」三分区叙事。
 * 锚点切片 + 分区归属 + 四态互斥链相邻 + 交互真消费 + 字段按名 + 守卫锚点。
 * 删分区/拆散四态链/交互旁路/位置拆分/script 篡改回退即变红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const P = readFileSync(resolve(import.meta.dirname, './browse.vue'), 'utf8')

const A_OPEN = `<view class="filter-section" role="region" aria-label="浏览筛选">`
const B_OPEN = `<view class="list-section" role="region" aria-label="只读列表">`
const C_OPEN = `<view class="detail-section" role="region" aria-label="详情">`

function between(source: string, start: string, end: string): string {
  const a = source.indexOf(start)
  const b = source.indexOf(end, a + 1)
  expect(a, 'missing start anchor: ' + start).toBeGreaterThanOrEqual(0)
  expect(b, 'missing end anchor: ' + end).toBeGreaterThan(a)
  return source.slice(a, b)
}

describe('t90 R24 浏览页三分区契约', () => {
  const script = P.slice(0, P.indexOf('<template>'))
  const style = P.slice(P.indexOf('<style'))
  const filter = between(P, A_OPEN, B_OPEN)
  const list = between(P, B_OPEN, C_OPEN)
  const detail = P.slice(P.indexOf(C_OPEN), P.indexOf('</template>'))

  it('三分区语义锚点存在且顺序为 浏览筛选 → 只读列表 → 详情', () => {
    const a = P.indexOf(A_OPEN)
    const b = P.indexOf(B_OPEN)
    const c = P.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(P).toContain('role="region"')
    expect(P).toContain('aria-label="浏览筛选"')
    expect(P).toContain('aria-label="只读列表"')
    expect(P).toContain('aria-label="详情"')
    expect(script).not.toContain('role="region"')
  })

  it('筛选区三页签真消费：tabs v-for + on 态 + switchTab 点击/键盘，禁死页签', () => {
    expect(filter).toContain(`class="tabs ai-brand-fill"`)
    expect(filter).toContain(`v-for="t in tabs"`)
    expect(filter).toContain(`class="tab ai-brand-fill"`)
    expect(filter).toContain(`:class="{ on: tab === t.key }"`)
    expect(filter).toContain(`:aria-label="t.label"`)
    expect(filter).toContain(`@tap="switchTab(t.key)"`)
    expect(filter).toContain(`@keydown.enter="switchTab(t.key)"`)
    expect(filter).toContain(`@keydown.space.prevent="switchTab(t.key)"`)
    expect(filter).toContain(`{{ t.label }}`)
    expect(script).toContain(`function switchTab(key: TabKey): void {`)
    expect(script).toContain(`void load([])`)
  })

  it('列表区四态互斥链相邻且真消费：loading→error→empty→else，禁拆散/跨区', () => {
    const lines = list.split('\n')
    // 四态为多行块（含子行与闭标签），取顶层元素开标签行序列（4 空格缩进）；
    // 与 R23 单行块 lines[idx+1..3] 同构：任一顶层 spacer 插入都会挤占位次而转红。
    const openings = lines.filter((l: string) => /^    <[a-zA-Z]/.test(l))
    const loadingIdx = openings.findIndex((l: string) => l.includes('v-if="loading"'))
    expect(loadingIdx, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(openings[loadingIdx + 1], 'error 态未紧随 loading').toContain('v-else-if="rows.length === 0 && loadError"')
    expect(openings[loadingIdx + 2], 'empty 态未紧随 error').toContain('v-else-if="rows.length === 0"')
    expect(openings[loadingIdx + 3], 'else 态未紧随 empty').toContain('v-else>')
    expect(list).toContain(`ai-skeleton-list`)
    expect(list).toContain(`{{ loadError }}`)
    expect((list.match(/class="retry-btn"/g) ?? []).length).toBe(2)
    expect(list).toContain(`aria-label="刷新浏览数据"`)
    expect(list).toContain(`@tap="load()"`)
    expect(list).toContain(`aria-label="去搜索"`)
    expect(list).toContain(`@tap="goSearch"`)
    expect(list).toContain(`error-banner`)
    expect(list).toContain(`v-for="(r, i) in rows"`)
    expect(list).toContain(`class="card"`)
    expect(list).toContain(`@tap="open(r)"`)
    expect(list).toContain(`{{ nameOf(r) }}`)
    expect(list).toContain(`descOf(r)`)
    expect(list).not.toContain(A_OPEN)
    expect(list).not.toContain(C_OPEN)
    expect((list.match(/role="region"/g) ?? []).length).toBe(1)
  })

  it('详情区 detailLoading/detail 链相邻且真消费：关闭详情 + detailText 按名渲染', () => {
    const lines = detail.split('\n')
    // 同列表链：取顶层元素开标签行序列，顶层 spacer 插入会挤占位次而转红。
    const openings = lines.filter((l: string) => /^    <[a-zA-Z]/.test(l))
    const loadingIdx = openings.findIndex((l: string) => l.includes('v-if="detailLoading"'))
    expect(loadingIdx, '缺 detailLoading 态').toBeGreaterThanOrEqual(0)
    expect(openings[loadingIdx + 1], 'detail 态未紧随 detailLoading').toContain('v-else-if="detail"')
    expect(detail).toContain(`ai-skeleton-list`)
    expect(detail).toContain(`class="detail"`)
    expect(detail).toContain(`aria-label="关闭详情"`)
    expect(detail).toContain(`@tap="detail = null"`)
    expect(detail).toContain(`@keydown.enter="detail = null"`)
    expect(detail).toContain(`{{ detailText() }}`)
    expect(script).toContain(`function detailText(): string {`)
    expect(script).toContain(`JSON.stringify(detail.value, null, 2)`)
    expect(detail).not.toContain('.split(')
    expect(detail).not.toContain('parts[0]')
  })

  it('script 关键业务逻辑逐字零改：load/switchTab/open 三链 + 竞态守卫 + 字段按名', () => {
    expect(script).toContain(`async function load(previousRows: Row[] = rows.value): Promise<void> {`)
    expect(script).toContain(`const token = listGate.begin()`)
    expect(script).toContain(`await loadBrowseRows(() => fetchList(), previousRows)`)
    expect(script).toContain(`if (!listGate.isLatest(token)) return`)
    expect(script).toContain(`portalApi.pageList('default')`)
    expect(script).toContain(`queryviewApi.viewList('all')`)
    expect(script).toContain(`cmsApi.columnList()`)
    expect(script).toContain(`function switchTab(key: TabKey): void {`)
    expect(script).toContain(`if (tab.value === key) return`)
    expect(script).toContain(`async function open(r: Row): Promise<void> {`)
    expect(script).toContain(`const token = detailGate.begin()`)
    expect(script).toContain(`if (!detailGate.isLatest(token)) return`)
    expect(script).toContain(`function goSearch() {`)
    expect(script).toContain(`uni.navigateTo({ url: '/pages/search/search' })`)
    expect(script).toContain(`function nameOf(r: Row): string {`)
    expect(script).toContain(`r.name ?? r.title ?? r.flag ?? r.id ?? '未命名'`)
    expect(script).toContain(`function descOf(r: Row): string {`)
    expect(script).toContain(`r.description ?? r.alias ?? r.category ?? r.type`)
    expect(list).not.toContain('parts[0]')
    expect(list).not.toContain('.split(')
  })

  it('守卫零破坏：surfaceGradient/品牌令牌/键盘可达/令牌色 保留', () => {
    expect(P).toContain(`class="page ai-surface-gradient"`)
    expect(P).toContain(`class="tabs ai-brand-fill"`)
    expect(P).toContain(`empty-guide`)
    expect(P).toContain(`aria-label="重新加载浏览数据"`)
    expect(P).toContain(`aria-label="关闭详情"`)
    expect(P).toContain(`role="button"`)
    expect(P).toContain(`tabindex="0"`)
    expect(P).toContain(`@keydown.space.prevent=`)
    const taps = P.split('\n').filter((l: string) => l.includes('@tap='))
    expect(taps.length).toBeGreaterThanOrEqual(7)
    expect(style).not.toContain(`role="button"`)
    expect(style).not.toContain(`@keydown`)
    expect(P).not.toMatch(/color: #[0-9a-fA-F]{3,6}/)
    expect(P).not.toMatch(/background: #[0-9a-fA-F]{3,6}/)
  })
})
