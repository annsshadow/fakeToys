// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R54 RED→GREEN 契约：H5 搜索页三处伪按钮键盘可达（WCAG 2.1 SC2.1.1 / 4.1.2）。
 * 结果卡片 openRow + 两处 retry doSearch 补 role=button + tabindex=0 + aria-label
 * + @keydown.enter.prevent/.space.prevent 复用原 handler；@tap 原行为零改、无新增独立 handler。
 * 行为级活断言：按行定位 + 解析 @tap/@keydown handler 一致性，禁整体 sha256 静态放过（R41-F1/R43-F1）。
 * mock 严格塞真实信封 {data:{designList,viewList}}，禁塞端点不返回字段自证（R47-F1）。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const src = readFileSync(resolve(here, 'search.vue'), 'utf8')
const facade = readFileSync(resolve(here, '../../services/index.ts'), 'utf8')
const allLines = src.split('\n')

function linesWith(needle: string): { line: number; text: string }[] {
  return allLines.map((text, i) => ({ line: i + 1, text })).filter((x) => x.text.includes(needle))
}
function lineWith(needle: string): { line: number; text: string } {
  const hit = linesWith(needle)[0]
  expect(hit, '缺少锚点: ' + needle).toBeDefined()
  return hit
}
function a11yAttrs(text: string): void {
  expect(text).toContain('role="button"')
  expect(text).toContain('tabindex="0"')
  expect(text).toMatch(/aria-label=/)
  expect(text).toContain('@keydown.enter.prevent=')
  expect(text).toContain('@keydown.space.prevent=')
}
function attrValue(text: string, attr: string): string {
  const key = attr + '="'
  const i = text.indexOf(key)
  if (i < 0) return ''
  const start = i + key.length
  return text.slice(start, text.indexOf('"', start))
}

function bodyOf(source: string, signature: string): string {
  const start = source.indexOf(signature)
  if (start < 0) throw new Error('未找到函数: ' + signature)
  const open = source.indexOf('{', start)
  let depth = 0
  for (let i = open; i < source.length; i++) {
    if (source[i] === '{') depth++
    else if (source[i] === '}') {
      depth--
      if (depth === 0) return source.slice(open + 1, i)
    }
  }
  throw new Error('花括号未配对: ' + signature)
}
const doBody = bodyOf(src, 'async function doSearch()')
  .replace(/ as \{[^}]*\}/g, '')
  .replace(/ as Row\[\]/g, '')
  .replace(/const (\w+): Row\[\]/g, 'const $1')
  .replace(/: string\[\]/g, '')
const AsyncFn = Object.getPrototypeOf(async () => {}).constructor

async function runSearch(gResp: unknown, bResp: unknown, kw: string): Promise<{ rows: Array<Record<string, unknown>> }> {
  const rowBox: { value: Array<Record<string, unknown>> } = { value: [] }
  const keyword = { value: kw }
  const loading = { value: false }
  const searched = { value: false }
  const searchError = { value: '' }
  const searchApi = {
    global: async (): Promise<unknown> => gResp,
    bbsSubject: async (): Promise<unknown> => bResp,
  }
  const loadErr = (label: string, error: unknown): string =>
    label + '：' + ((error as { message?: string })?.message ?? '未知错误')
  const fn = new AsyncFn(
    'keyword', 'loading', 'searched', 'searchError', 'rows', 'searchApi', 'describeLoadError', doBody,
  )
  await fn(keyword, loading, searched, searchError, rowBox, searchApi, loadErr)
  return { rows: rowBox.value }
}

describe('R54 H5 搜索页伪按钮键盘可达契约', () => {
  it('两处 retry 补 a11y 属性并复用 doSearch（固定 label）', () => {
    const retries = linesWith('class="retry-btn"')
    expect(retries.length).toBe(2)
    retries.forEach(({ text }) => {
      a11yAttrs(text)
      expect(text).toContain('aria-label="重新检索"')
      expect(attrValue(text, '@tap')).toBe('doSearch')
      expect(attrValue(text, '@keydown.enter.prevent')).toBe('doSearch')
      expect(attrValue(text, '@keydown.space.prevent')).toBe('doSearch')
    })
  })

  it('结果卡片补 a11y 属性并复用 openRow（动态 label 含 titleOf(r)）', () => {
    const card = lineWith('class="card"')
    a11yAttrs(card.text)
    expect(card.text).toContain(':aria-label=')
    expect(card.text).toContain('titleOf(r)')
    expect(attrValue(card.text, '@tap')).toBe('openRow(r)')
    expect(attrValue(card.text, '@keydown.enter.prevent')).toBe('openRow(r)')
    expect(attrValue(card.text, '@keydown.space.prevent')).toBe('openRow(r)')
  })

  it('三处 @tap 原 handler 保留且业务 handler 函数体零改（鼠标零回归）', () => {
    expect(linesWith('@tap="doSearch"').length).toBeGreaterThanOrEqual(3)
    expect(linesWith('@tap="openRow(r)"').length).toBe(1)
    expect(src).toContain('async function doSearch(): Promise<void> {')
    expect(src).toContain('function titleOf(r: Row): string {')
    expect(src).toContain('function openRow(r: Row) {')
  })

  it('行为级活断言：三处伪按钮 keydown 与 @tap 复用同一 handler（决定性核心）', () => {
    const targets = [...linesWith('class="retry-btn"'), lineWith('class="card"')]
    expect(targets.length).toBe(3)
    targets.forEach(({ text, line }) => {
      const tap = attrValue(text, '@tap')
      const enter = attrValue(text, '@keydown.enter.prevent')
      const space = attrValue(text, '@keydown.space.prevent')
      expect(enter, 'L' + line + ' enter 必须复用 @tap handler').toBe(tap)
      expect(space, 'L' + line + ' space 必须复用 @tap handler').toBe(tap)
      expect(['doSearch', 'openRow(r)']).toContain(tap)
    })
  })

  it('无新增独立 handler：三处各含 enter+space 共 6 个 keydown，仅 doSearch / openRow(r)', () => {
    const keydowns = linesWith('@keydown')
    expect(keydowns.length).toBe(3)
    keydowns.forEach(({ text }) => {
      const enter = attrValue(text, '@keydown.enter.prevent')
      const space = attrValue(text, '@keydown.space.prevent')
      expect(['doSearch', 'openRow(r)']).toContain(enter)
      expect(['doSearch', 'openRow(r)']).toContain(space)
    })
  })

  it('守卫：script 业务链与 style 段零改', () => {
    const scriptPart = src.slice(src.indexOf('<script'), src.indexOf('</script>'))
    const stylePart = src.slice(src.indexOf('<style'))
    expect(scriptPart).toContain('searchApi.global(kw)')
    expect(scriptPart).toContain('searchApi.bbsSubject(kw)')
    expect(scriptPart).toContain('env.designList')
    expect(scriptPart).toContain('env.viewList')
    expect(stylePart).not.toContain('role="button"')
    expect(stylePart).not.toContain('tabindex')
    expect(stylePart).not.toContain('@keydown')
  })

  it('mock 塞真实信封 {data:{designList,viewList}} 解包为行，禁塞端点外字段自证', async () => {
    const realEnvelope = { data: { key: 'kw', designList: [{ id: 'g1', title: '全局一' }], viewList: [{ id: 'v1', name: '视图一' }] } }
    expect(Object.keys(realEnvelope.data).sort()).toEqual(['designList', 'key', 'viewList'])
    const ctx = await runSearch(realEnvelope, { data: { data: [] } }, 'kw')
    expect(ctx.rows.length).toBe(2)
    expect(ctx.rows[0]._from).toBe('全局')
  })

  it('三点实证端点零改：门面 searchApi.global 仍 POST /api/queryview/search', () => {
    expect(facade).toContain("mapi.post<Record<string, unknown>[]>('/api/queryview/search', { key: keyword })")
  })
})
