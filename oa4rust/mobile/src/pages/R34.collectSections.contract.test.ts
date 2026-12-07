// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, it, expect } from 'vitest'

const P = resolve(import.meta.dirname, './collect/collect.vue')
const SRC = readFileSync(P, 'utf8')
const sha256 = (s: string): string => createHash('sha256').update(s).digest('hex')

const HEAD_SCRIPT = 'ead8c218acdd8c446e37a1861c569bacc2952b5e490247efc9a9bf69ea76514e'
const HEAD_STYLE = '337996fb8de4f6d514fe82b376942594769ca6220933457e3685cd48ced05351'

const A_OPEN = '<view class="collect-overview ai-panel" role="region" aria-label="收藏概览">'
const B_OPEN = '<view class="collect-sections" role="region" aria-label="收藏状态">'
const C_OPEN = '<view v-else class="list" role="region" aria-label="收藏列表">'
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
const style = SRC.slice(SRC.indexOf('<style'))

describe('R34 collect.vue 三分区 IA 行为契约', () => {
  it('①三分区 role=region 顺序与切片归属', () => {
    expect(SRC.match(/role="region"/g)?.length ?? 0).toBe(3)
    const a = SRC.indexOf(A_OPEN)
    const b = SRC.indexOf(B_OPEN)
    const c = SRC.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(SRC.match(/aria-label="收藏概览"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="收藏状态"/g)?.length ?? 0).toBe(1)
    expect(SRC.match(/aria-label="收藏列表"/g)?.length ?? 0).toBe(1)
    expect(A_OPEN).toContain('ai-panel')
    expect(overviewSlice).not.toContain('v-if="loading')
    expect(statusSlice).toContain('v-if="loading && !loaded"')
    expect(statusSlice).toContain('去浏览内容')
    expect(statusSlice).toContain('暂无收藏')
    expect(statusSlice).not.toContain('v-for="r in rows"')
    expect(listSlice).toContain('error-banner')
    expect(listSlice).toContain('v-for="r in rows"')
    expect(listSlice).toContain('item-del')
    expect(listSlice).not.toContain('v-if="loading && !loaded"')
  })

  it('②收藏概览真实计数非硬编码', () => {
    expect(overviewSlice).toContain('{{ rows.length }}')
    expect(script).toContain('const rows = ref<')
    expect(/已收藏\s*\d+\s*项/.test(overviewSlice)).toBe(false)
  })

  it('③四态互斥链严格逐行相邻', () => {
    const chainSrc = SRC.slice(SRC.indexOf(B_OPEN) + B_OPEN.length, SRC.indexOf(TPL_END))
    const openings = chainSrc.split('\n').filter((l) => /^    <[a-zA-Z]/.test(l))
    const loadingIdx = openings.findIndex((l) => l.includes('v-if="loading && !loaded"'))
    expect(loadingIdx, '缺 loading 态').toBeGreaterThanOrEqual(0)
    expect(openings[loadingIdx + 1], 'error 态未紧随 loading').toContain('v-else-if="rows.length === 0 && loadError"')
    expect(openings[loadingIdx + 2], 'empty 态未紧随 error').toContain('v-else-if="loaded && rows.length === 0"')
    expect(openings[loadingIdx + 3], 'list 未紧随 empty').toContain('v-else class="list"')
  })

  it('④交互真消费与 R558 六类伪按钮 a11y 锚点保留', () => {
    expect((SRC.match(/class="retry-btn" role="button" tabindex="0" aria-label="重试" @tap="load" @keydown.enter="load" @keydown.space.prevent="load"/g) ?? []).length).toBe(2)
    expect(SRC).toContain('class="empty-guide-link ai-pressable primary" role="button" tabindex="0" aria-label="去浏览内容" @tap="goBrowse" @keydown.enter="goBrowse" @keydown.space.prevent="goBrowse"')
    expect(SRC).toContain('class="empty-guide-link ai-pressable" role="button" tabindex="0" aria-label="刷新" @tap="load" @keydown.enter="load" @keydown.space.prevent="load"')
    expect(SRC).toContain('class="item" role="button" tabindex="0" :aria-label="\'查看\' + r.title + \'详情\'" @tap="openUrl(r)" @keydown.enter="openUrl(r)" @keydown.space.prevent="openUrl(r)"')
    expect(SRC).toContain('class="item-del" :class="{ disabled: removingId !== \'\' }" role="button" tabindex="0" :aria-label="\'删除\' + r.title" @tap.stop="removeRow(r)" @keydown.enter.stop="removeRow(r)" @keydown.space.stop.prevent="removeRow(r)"')
    for (const h of ['async function load()', 'function openUrl(row: { url: string })', 'async function removeRow(row: { id: string; title: string })', 'function goBrowse()']) expect(script).toContain(h)
  })

  it('⑤script/style sha256 与 HEAD 基线一致', () => {
    expect(sha256(script)).toBe(HEAD_SCRIPT)
    expect(sha256(style)).toBe(HEAD_STYLE)
    expect(script).not.toContain('role="region"')
    expect(style).not.toContain('role="region"')
  })

  it('⑥守卫锚点保留、样式零改、无死控件', () => {
    expect(SRC).toContain('class="page ai-surface-gradient"')
    expect(SRC).toContain('class="empty-guide ai-brand-fill"')
    expect(style).not.toContain('@tap')
    expect(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/.test(style)).toBe(false)
    expect(SRC).not.toContain('<input')
    expect(SRC).not.toContain('<checkbox')
  })
})
