// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * R17 移动端通讯录 IA RED→GREEN 契约：
 * 模板按「查找与切换 → 名册列表 → 详情」三分区（role=region + aria-label）组织，
 * script(1-190) 逐字零改；交互必须真消费响应式状态，禁止死控件（R6-F1）与位置拆分（R11-F1）。
 * 断言为行为/结构级：按分区锚点切片后校验事件绑定与字段读取，删分区/旁路交互/篡改 script 均转红。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const root = resolve(import.meta.dirname, '..')
const src = readFileSync(resolve(root, 'pages/contacts/contacts.vue'), 'utf8')

const A = '<view class="search-section" role="region" aria-label="查找与切换">'
const B = '<view class="roster-section" role="region" aria-label="名册列表">'
const C = '<view class="detail-section" role="region" aria-label="详情">'

function region(start: string, end: string): string {
  const s = src.indexOf(start)
  if (s < 0) throw new Error(`缺少分区开锚点: ${start}`)
  const e = src.indexOf(end, s + start.length)
  if (e < 0) throw new Error(`缺少分区闭锚点: ${end}`)
  return src.slice(s, e)
}
const searchRegion = (): string => region(A, B)
const rosterRegion = (): string => region(B, C)
const detailRegion = (): string => region(C, '<style scoped>')

describe('R17 通讯录三分区 IA 契约', () => {
  it('三分区 role=region 语义锚点存在且顺序为 查找→名册→详情', () => {
    const ia = src.indexOf(A)
    const ib = src.indexOf(B)
    const ic = src.indexOf(C)
    expect(ia, A).toBeGreaterThanOrEqual(0)
    expect(ib, B).toBeGreaterThanOrEqual(0)
    expect(ic, C).toBeGreaterThanOrEqual(0)
    expect(ia).toBeLessThan(ib)
    expect(ib).toBeLessThan(ic)
    for (const anchor of [A, B, C]) {
      expect(anchor).toContain('role="region"')
      expect(anchor).toMatch(/aria-label="[^"]+"/)
    }
  })

  it('查找区真消费搜索与三模式切换（非死控件）', () => {
    const s = searchRegion()
    for (const needle of [
      'v-model="keyword"', '@confirm="doSearch"', '@tap="doSearch"',
      'aria-label="通讯录搜索关键词"',
      ":class=\"{ 'is-active': mode === 'person' }\"",
      ":class=\"{ 'is-active': mode === 'unit' }\"",
      ":class=\"{ 'is-active': mode === 'group' }\"",
      'role="tablist"',
      "switchMode('person')", "switchMode('unit')", "switchMode('group')",
      'role="tab"', 'tabindex="0"',
      'aria-label="人员"', 'aria-label="单位"', 'aria-label="群组"',
    ]) expect(s, needle).toContain(needle)
  })

  it('名册区真消费列表/骨架/错误/空态与详情/会话跳转（非死控件）', () => {
    const s = rosterRegion()
    for (const needle of [
      "listView === 'loading'", "listView === 'error'", "listView === 'empty'",
      "orgView === 'loading'", "orgView === 'error'", "orgView === 'empty'",
      '@tap="openPerson(row)"', 'openUnit(o)',
      '@tap="loadOrg()"', '@tap="search()"',
      'v-for="(row, i) in rows"',
      "v-for=\"(o, i) in mode === 'unit' ? units : groups\"",
      'o2-empty-guide', 'ai-skeleton-list',
      'class="o2-list-row is-actionable"',
    ]) expect(s, needle).toContain(needle)
  })

  it('详情区消费单位/人员详情且字段按名取值（禁位置拆分死数据）', () => {
    const s = detailRegion()
    for (const needle of [
      'v-if="unitPeopleName && !detail"', '@tap="closeUnitPeople"',
      'v-for="(p, i) in unitPeople"', '@tap="openPerson(p)"',
      'v-if="detail"', '@tap="detail = null"',
      'nameOf(detail)', 'subOf(detail)',
      'identities.length', 'roles.length', 'orgNameOf(x)',
    ]) expect(s, needle).toContain(needle)
    expect(s).not.toContain(".split(' · ')")
    expect(s).not.toContain('parts[0]')
    expect(s).not.toContain('parts[1]')
  })

  it('script 关键逻辑逐字保留（搜索/切换/详情/会话/竞态守卫）', () => {
    for (const needle of [
      'function switchMode(next: Mode): void',
      'if (mode.value === next) return',
      'function doSearch()',
      'void search()',
      'personDetailGate.begin()',
      'unitPeopleGate.begin()',
      'Promise.allSettled([orgApi.personIdentities(flag), orgApi.personRoles(flag)])',
      'orgApi.personByUnitDirect([unit])',
      'orgApi.personByUnitNested([unit])',
      'if (!unitPeopleGate.isLatest(token)) return',
      'if (!personDetailGate.isLatest(token)) return',
      'function closeUnitPeople(): void',
    ]) expect(src, needle).toContain(needle)
  })

  it('守卫锚点保留：o2 组件类 / ai 品牌锚点 / 语义色令牌无硬编码', () => {
    expect(src).toContain('class="o2-list-row is-actionable"')
    expect(src).toContain('class="o2-empty-guide"')
    expect(src).toMatch(/class="[^"]*\bai-[a-z-]+\b[^"]*"/)
    expect(src).toContain('aria-label="通讯录搜索关键词"')
    expect(src).not.toMatch(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b/)
  })
})
