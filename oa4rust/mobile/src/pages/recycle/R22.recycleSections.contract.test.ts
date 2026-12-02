// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R22 RED→GREEN 契约：回收站页模板重组为三分区叙事
 * 「回收站列表（四态+条目卡片+单条彻底删除）→条目详情（详情卡+关闭）→批量操作（清空回收站）」。
 * 行为级：分区锚点顺序 + 锚点切片 + 分区内真消费四态/事件 + script 关键逻辑逐字 + 守卫锚点。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const P = resolve(import.meta.dirname, 'recycle.vue')
const src = readFileSync(P, 'utf8')

const A_OPEN = '<view class="list-section" role="region" aria-label="回收站列表">'
const B_OPEN = '<view class="detail-section" role="region" aria-label="条目详情">'
const C_OPEN = '<view class="batch-section" role="region" aria-label="批量操作">'

function between(start: string, end: string): string {
  const i = src.indexOf(start)
  const j = src.indexOf(end)
  if (i < 0) throw new Error('missing start anchor: ' + start)
  if (j < 0) throw new Error('missing end anchor: ' + end)
  if (i >= j) throw new Error('anchors out of order: ' + start + ' >= ' + end)
  return src.slice(i, j)
}

const tpl = between('<template>', '</template>')
const listSlice = between(A_OPEN, B_OPEN)
const detailSlice = between(B_OPEN, C_OPEN)
const batchSlice = between(C_OPEN, '</template>')
const script = src.slice(0, src.indexOf('<template>'))

describe('R22 回收站三分区行为契约', () => {
  it('三分区 role=region+aria-label 锚点顺序正确', () => {
    const a = tpl.indexOf(A_OPEN)
    const b = tpl.indexOf(B_OPEN)
    const c = tpl.indexOf(C_OPEN)
    expect(a).toBeGreaterThanOrEqual(0)
    expect(b).toBeGreaterThan(a)
    expect(c).toBeGreaterThan(b)
    expect(tpl).toContain('role="region"')
  })

  it('列表区真消费四态与事件：骨架/error retry/empty 刷新+去文档/banner/v-for 卡片 showDetail+remove', () => {
    expect(listSlice).toContain("v-if=\"listView === 'loading'\"")
    expect(listSlice).toContain('ai-skeleton-list')
    expect(listSlice).toContain("v-else-if=\"listView === 'error'\"")
    expect(listSlice).toContain('{{ loadError }}')
    const retry = listSlice.split('class="retry-btn"')
    expect(retry.length).toBeGreaterThanOrEqual(3)
    expect(retry.slice(1).every((s) => s.includes('@tap="load()"') || s.includes('@keydown.enter="load()"'))).toBe(true)
    expect(listSlice).toContain("v-else-if=\"listView === 'empty'\"")
    expect(listSlice).toContain('class="empty-guide ai-brand-fill"')
    expect(listSlice).toContain('🗑️')
    expect(listSlice).toContain('@tap="goDoc"')
    expect(listSlice).toContain('v-if="loadError && rows.length > 0"')
    expect(listSlice).toContain('v-for="(r, i) in rows"')
    expect(listSlice).toContain('class="card-title"')
    expect(listSlice).toContain('@tap="showDetail(r)"')
    expect(listSlice).toContain('{{ nameOf(r) }}')
    expect(listSlice).toContain('{{ metaOf(r) }}')
    expect(listSlice).toContain('<button class="btn danger" :disabled="busy" @tap="remove(r)">彻底删除</button>')
  })

  it('详情区真渲染 detailText() 且关闭绑定 detail = null', () => {
    expect(detailSlice).toContain('v-if="detail"')
    expect(detailSlice).toContain('class="card detail"')
    expect(detailSlice).toContain('{{ nameOf(detail) }}')
    expect(detailSlice).toContain('{{ detailText() }}')
    expect(detailSlice).toContain('class="detail-close"')
    expect(detailSlice).toContain('@tap="detail = null"')
    expect(detailSlice).toContain('aria-label="关闭详情"')
  })

  it('批量区清空按钮真绑定 emptyAll 条件 rows.length > 0', () => {
    expect(batchSlice).toContain('v-if="rows.length > 0"')
    expect(batchSlice).toContain('class="btn empty"')
    expect(batchSlice).toContain(':disabled="busy"')
    expect(batchSlice).toContain('@tap="emptyAll"')
    expect(batchSlice).toContain('清空回收站')
  })

  it('script 关键逻辑逐字保留（load/listState/remove/详情守卫/emptyAll/goDoc/按名取值）', () => {
    expect(script).toContain('listState({ loading: loading.value, loaded: true, count: rows.value.length, error: loadError.value })')
    expect(script).toContain('async function load(previousRows: Row[] = rows.value): Promise<void> {')
    expect(script).toContain('() => recycleApi.list()')
    expect(script).toContain("label: '回收站加载失败'")
    expect(script).toContain('r.name ?? r.title ?? r.fileName ?? r.id ?? \'未命名\'')
    expect(script).toContain('async function remove(r: Row): Promise<void> {')
    expect(script).toContain('await recycleApi.remove(id)')
    expect(script).toContain('await load(rows.value.filter((r) => String(r.id ?? \'\') !== id))')
    expect(script).toContain('const token = detailGate.begin()')
    expect(script).toContain('await recycleApi.detail(id)')
    expect(script).toContain('if (!detailGate.isLatest(token)) return')
    expect(script).toContain('return JSON.stringify(detail.value, null, 2)')
    expect(script).toContain('async function emptyAll(): Promise<void> {')
    expect(script).toContain('await recycleApi.empty()')
    expect(script).toContain('await load([])')
    expect(script).toContain("url: '/pages/doc/doc'")
  })

  it('守卫锚点：a11y 原样 + 原生 button 字面量 + ai/令牌/禁十六进制', () => {
    expect(tpl).toContain('role="button"')
    expect(tpl).toContain('tabindex="0"')
    expect(tpl).toMatch(/aria-label=/)
    expect(tpl).toContain('@keydown.enter=')
    expect(tpl).toContain('@keydown.space.prevent=')
    expect(tpl).toContain(':aria-label="\'查看\' + nameOf(r) + \'详情\'"')
    expect(tpl).toContain('<button class="btn danger" :disabled="busy" @tap="remove(r)">彻底删除</button>')
    expect(tpl).toContain('<button v-if="rows.length > 0" class="btn empty" :disabled="busy" @tap="emptyAll">清空回收站</button>')
    expect(tpl).toContain('class="page ai-surface-gradient"')
    expect(tpl).toContain('class="empty-guide ai-brand-fill"')
    const style = src.slice(src.indexOf('<style'))
    expect(style).not.toContain('role="button"')
    expect(style).not.toContain('tabindex=')
    expect(style).not.toContain('@keydown')
    expect(src).not.toMatch(/#[0-9a-fA-F]{3,8}\b/)
  })
})
