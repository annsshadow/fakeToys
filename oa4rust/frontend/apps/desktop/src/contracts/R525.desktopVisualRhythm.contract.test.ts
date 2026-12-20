// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R525 桌面端视觉节奏统一契约。
 * 背景：卡片基准内边距是 var(--space-5)，但各视图的 scoped 规则把它压成 12/16/20/32px 并存；
 * 表格单元格被 ui 主题与视图规则改成 12px 16px；/workbench/today 的 h1 单独放大到 2xl/400；
 * 收藏链接与文件夹名列溢出被省略号吞掉且没有查看完整值的手段。
 * 本契约守住收敛后的单一来源：o2-design.css 覆盖层只允许 16/24 两档令牌、表格节奏引用令牌且
 * 不钉行高、hero 标题与全站同档、两处截断列提供 title。
 * 反证：把覆盖值改回 12px、把标题改回 2xl、删掉文件夹名的 title，对应断言都会失守。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'
// t650：源码文本断言不依赖格式（空白/换行/缩进）——比较前统一折叠空白。
const normSrc = (s: unknown): string => String(s).replace(/\s+/g, ' ').trim()


const APP = resolve(import.meta.dirname, '..')
const read = (p: string) => readFileSync(resolve(APP, p), 'utf8')
const css = () => read('styles/o2-design.css')
const today = () => read('views/WorkbenchToday.vue')
const collect = () => read('views/CollectView.vue')
const files = () => read('views/ContentFilesView.vue')

const CARD_BASE = '.o2-card { padding: var(--space-5) !important; }'
const CARD_COMPACT = '.o2-card.o2-list-row,'
const TABLE_RHYTHM = '.o2-table th, .o2-table td { padding: var(--space-2) var(--space-3) !important; line-height: 1.5; }'

const cardBase = (t: string): boolean => t.includes(CARD_BASE)
const tableRhythm = (t: string): boolean => t.includes(TABLE_RHYTHM)
const heroUnified = (t: string): boolean => !t.includes('font-size: var(--font-size-2xl)') && /\.today-hero h1 \{[^}]*font-size: 20px;[^}]*font-weight: 700;/.test(t)
const folderTitle = (t: string): boolean => /class="folder-name"[^>]*:title=/.test(t)
const collectTitle = (t: string): boolean => /class="collect-link"[^>]*:title="String\(row\.url\)"/.test(t)

describe('R525 桌面端视觉节奏统一', () => {
  it('正向①：卡片默认内边距收敛到 --space-5，紧凑卡片与 <=1040px 用 --space-4', () => {
    const t = css()
    expect(cardBase(t)).toBe(true)
    expect(t).toContain(CARD_COMPACT)
    expect(t).toMatch(/@media \(max-width: 1040px\) \{\s*\.o2-card \{ padding: var\(--space-4\) !important; \}\s*\}/)
  })

  it('正向②：表格 th/td 的纵向节奏引用令牌且固定 1.5 行高', () => {
    expect(tableRhythm(css())).toBe(true)
  })

  it('正向③：/workbench/today 的 h1 不再用 2xl，改为 20px/700', () => {
    expect(today()).not.toContain(normSrc('font-size: var(--font-size-2xl)'))
    expect(heroUnified(today())).toBe(true)
  })

  it('正向④：收藏链接与文件夹名列都提供 title（省略号之外的可查看手段）', () => {
    expect(collectTitle(collect())).toBe(true)
    expect(folderTitle(files())).toBe(true)
  })

  it('反证①：o2-design.css 不出现裸值 padding 12px/20px/32px', () => {
    expect(css()).not.toMatch(/padding:\s*(12px|20px|32px)/)
  })

  it('反证②：表格节奏不用 height 钉行高', () => {
    const rule = css().match(/\.o2-table th, \.o2-table td \{[^}]*\}/)?.[0] ?? ''
    expect(rule).not.toBe('')
    expect(rule).not.toMatch(/(^|[;{\s])height:/)
  })

  it('反证③：.o2-cell 的省略号规则仍在（修截断不得放开全站省略号）', () => {
    expect(css()).toMatch(/\.o2-cell \{[^}]*text-overflow: ellipsis/)
  })

  it('反证④：把卡片覆盖值改回 12px 后正向断言必失守', () => {
    const mutated = css().replace('padding: var(--space-5) !important', 'padding: 12px !important')
    expect(mutated).not.toBe(css())
    expect(cardBase(mutated)).toBe(false)
  })

  it('反证⑤：把 hero 标题改回 2xl 后正向断言必失守', () => {
    const mutated = today().replace('font-size: 20px', 'font-size: var(--font-size-2xl)')
    expect(mutated).not.toBe(today())
    expect(heroUnified(mutated)).toBe(false)
  })

  it('反证⑥：删掉文件夹名的 title 后正向断言必失守', () => {
    const mutated = files().replace(/\s:title="String\(folder\.name \?\? folder\.folderName \?\? '未命名目录'\)"/, '')
    expect(mutated).not.toBe(files())
    expect(folderTitle(mutated)).toBe(false)
  })
})
