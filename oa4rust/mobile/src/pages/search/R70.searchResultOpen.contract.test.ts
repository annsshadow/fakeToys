// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * R70 RED→GREEN 契约：全局搜索结果卡片死交互修复。
 * 决定性：openRow 按 _from 分流（论坛 navigateTo / 全局展开真实字段详情、再次收起、不造假链接）；
 * placeholder 删无源「文档」承诺；展开区遍历真实行字段且不新增 keydown（R54 恰3行锁）；
 * R28 script sha 基线动态同步。行为级 bodyOf + new Function 真执行，禁整体 sha/toContain 静态放过。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { createHash } from 'node:crypto'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const P = resolve(here, 'search.vue')
const src = readFileSync(P, 'utf8')
const r28src = readFileSync(resolve(here, '../R28.searchSections.contract.test.ts'), 'utf8')
const facade = readFileSync(resolve(here, '../../services/index.ts'), 'utf8')
const lines = src.split('\n')

function linesWith(needle: string): { line: number; text: string }[] {
  return lines.map((t, i) => ({ line: i + 1, text: t })).filter((x) => x.text.includes(needle))
}
function lineWith(needle: string): { line: number; text: string } {
  const hit = linesWith(needle)[0]
  expect(hit, '缺少锚点: ' + needle).toBeDefined()
  return hit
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
function sha256(s: string): string {
  return createHash('sha256').update(s).digest('hex')
}

const openBody = bodyOf(src, 'function openRow')
const Fn = Object.getPrototypeOf(function () {}).constructor

interface RunOut { nav: string[]; expanded: { value: unknown } }
function runOpenRow(r: Record<string, unknown>, initial?: unknown): RunOut {
  const nav: string[] = []
  const uni = { navigateTo: (o: { url: string }) => { nav.push(o.url) } }
  const expanded = { value: initial as unknown }
  const fn = new Fn('r', 'uni', 'expandedRow', openBody.replace(/\bRow\b/g, 'Object'))
  fn(r, uni, expanded)
  return { nav, expanded }
}

const script = src.slice(0, src.indexOf('<template>'))
const tpl = src.slice(src.indexOf('<template>'), src.indexOf('</template>'))

describe('R70 全局搜索结果卡片死交互修复契约', () => {
  it('决定性：论坛行仍 navigateTo 深链且 URL 含转义 id', () => {
    const out = runOpenRow({ _from: '论坛', id: 't/1' })
    expect(out.nav.length).toBe(1)
    expect(out.nav[0]).toBe('/pages/bbs/topic?id=t%2F1')
    expect(out.expanded.value).toBe(null)
  })

  it('决定性：全局行不跳转不造假链接，切换展开，再次点击收起', () => {
    const g = { _from: '全局', id: 'g1', name: '设计一' }
    const a = runOpenRow(g)
    expect(a.nav.length).toBe(0)
    expect(a.expanded.value).toBe(g)
    const b = runOpenRow(g, g)
    expect(b.expanded.value).toBe(null)
    expect(b.nav.length).toBe(0)
  })

  it('决定性：openRow 按 _from 分流且全局分支不含 navigateTo 伪造跳转', () => {
    expect(openBody).toContain("_from === '论坛'")
    const forumIdx = openBody.indexOf("'论坛'")
    expect(forumIdx).toBeGreaterThanOrEqual(0)
    const retIdx = openBody.indexOf('return', forumIdx)
    expect(retIdx, '论坛分支需 return 以隔离全局分支').toBeGreaterThan(forumIdx)
    const afterForum = openBody.slice(retIdx)
    expect(afterForum).not.toContain('navigateTo')
  })

  it('决定性：展开区遍历真实行字段（按名取值）不硬编码伪造字段', () => {
    const cardBlock = tpl.slice(tpl.indexOf('class="card"'))
    expect(cardBlock).toContain('v-for="(val, key) in r"')
    expect(cardBlock).toContain('{{ key }}')
    expect(cardBlock).toContain('{{ val }}')
    expect(cardBlock).not.toMatch(/\br\.\w+\s*=\s*['"]/)
  })

  it('决定性：placeholder 删无源「文档」承诺，文案对齐真实来源', () => {
    const ph = lineWith('placeholder=')
    expect(ph.text).not.toContain('文档')
    expect(ph.text).not.toContain('数据')
    expect(ph.text).toMatch(/主题|设计|视图/)
  })

  it('决定性：展开区不新增 keydown，全页恰3行，卡片原三属性保留', () => {
    const kd = linesWith('@keydown')
    expect(kd.length).toBe(3)
    const card = lineWith('class="card"')
    expect(card.text).toContain('role="button"')
    expect(card.text).toContain('tabindex="0"')
    expect(card.text).toContain('@tap="openRow(r)"')
    kd.forEach(({ text }) => {
      expect(text).toMatch(/@keydown\.enter\.prevent|@keydown\.space\.prevent/)
    })
  })

  it('论坛 card-go 保留 + 全局行展开提示（R28 锚点零回归）', () => {
    expect(tpl).toContain("r._from === '论坛' && r.id")
    expect(tpl).toContain('class="card-go"')
    expect(tpl).toMatch(/展开详情|收起详情/)
  })

  it('R28 script sha 基线动态同步 + 业务锚点保留 + 门面零改', () => {
    const m = r28src.match(/expect\(sha256\(script\)[^\n]*\)\.toBe\('([0-9a-f]{64})'\)/)
    expect(m, 'R28 script sha 基线行缺失').toBeDefined()
    expect(sha256(script)).toBe(m![1])
    expect(script).toContain('searchApi.global(kw)')
    expect(script).toContain('searchApi.bbsSubject(kw)')
    expect(facade).toContain("mapi.post<Record<string, unknown>[]>('/api/queryview/search', { key: keyword })")
  })
})
