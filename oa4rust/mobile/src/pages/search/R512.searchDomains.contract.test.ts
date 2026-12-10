// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * t90 / R512 三域搜索结果契约：搜索页消费 docList/processList/personList，
 * 占位符与副标题对齐真实能力，三域行独立展开且过滤 mobile/email。
 * 三条反证：删一组解包 / 改全局展开条件 / 删 PII 过滤。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const here = import.meta.dirname
const src = readFileSync(resolve(here, 'search.vue'), 'utf8')
const r70 = readFileSync(resolve(here, 'R70.searchResultOpen.contract.test.ts'), 'utf8')
const lines = src.split('\n')
const tpl = src.slice(src.indexOf('<template>'), src.indexOf('</template>'))

const DOMAINS = [
  { env: 'docList', label: '文档' },
  { env: 'processList', label: '流程' },
  { env: 'personList', label: '组织' },
]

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

function hasDomain(source: string, env: string, label: string): boolean {
  return (
    source.includes('Array.isArray(env.' + env + ') ? env.' + env + ' : []') &&
    source.includes("_from: '" + label + "'")
  )
}

function detailEntriesFn(source: string): (r: Record<string, unknown>) => Array<[string, unknown]> {
  const body = bodyOf(source, 'function detailEntries(r: Row)')
  const Fn = Object.getPrototypeOf(function () {}).constructor
  return new Fn('r', body) as (r: Record<string, unknown>) => Array<[string, unknown]>
}

const AsyncFn = Object.getPrototypeOf(async () => {}).constructor

/** 真执行 doSearch（同 R54 的类型剥离口径），证明三域行与来源标记是运行时行为。 */
async function runSearch(envelope: unknown): Promise<Array<Record<string, unknown>>> {
  const body = bodyOf(src, 'async function doSearch()')
    .replace(/ as \{[^}]*\}/g, '')
    .replace(/const (\w+): Row\[\]/g, 'const $1')
    .replace(/: string\[\]/g, '')
  const rowBox: { value: Array<Record<string, unknown>> } = { value: [] }
  const fn = new AsyncFn('keyword', 'loading', 'searched', 'searchError', 'rows', 'searchApi', 'describeLoadError', body)
  await fn(
    { value: '张三' },
    { value: false },
    { value: false },
    { value: '' },
    rowBox,
    { global: async () => envelope },
    (label: string, error: unknown) => label + '：' + String((error as { message?: string })?.message ?? '未知错误'),
  )
  return rowBox.value
}

/** R70:102 的实际断言：模板含全局展开条件与展开提示。 */
function r70WouldPass(template: string): boolean {
  return template.includes("r._from === '全局'") && template.includes('class="o2-cta-link"')
}

describe('t90 R512 三域搜索结果契约', () => {
  it('三域都被解包并标注中文来源，每组都有 Array.isArray 兜底', () => {
    for (const d of DOMAINS) {
      expect(src, d.env).toContain('env.' + d.env)
      expect(src, d.env).toContain('Array.isArray(env.' + d.env + ') ? env.' + d.env + ' : []')
      expect(src, d.env).toContain("_from: '" + d.label + "'")
      expect(hasDomain(src, d.env, d.label), d.env).toBe(true)
    }
  })

  it('占位符与副标题对齐真实三域能力', () => {
    expect(tpl).toContain('搜索文档、流程、人员…')
    expect(tpl).toContain('跨文档、流程、组织与查询设计的统一检索')
  })

  it('「共 N 条」摘要 role=status 且显示各域条数', () => {
    expect(tpl).toContain('role="status"')
    expect(tpl).toContain('共 {{ rows.length }} 条')
    for (const d of DOMAINS) expect(tpl).toContain("countFrom('" + d.label + "')")
  })

  it('全局行展开条件保持原样，三域行用独立条件', () => {
    expect(tpl).toContain("r._from === '全局' && expandedRow === r")
    expect(tpl).toContain("r._from !== '全局' && expandedRow === r")
    expect(r70WouldPass(tpl)).toBe(true)
  })

  it('三域详情执行 detailEntries：mobile/email 被过滤，其余字段保留', () => {
    const fn = detailEntriesFn(src)
    const keys = fn({ id: 'p1', name: '张三', mobile: '13800000000', email: 'a@b.com', category: '人员' }).map((e) => e[0])
    expect(keys).toEqual(['id', 'name', 'category'])
  })

  it('行为级：文档标题出现「文档」行、人员姓名出现「组织」行且详情不含手机号/邮箱', async () => {
    const rows = await runSearch({
      data: {
        designList: [{ id: 'd1', title: '设计一' }],
        viewList: [],
        docList: [{ id: 'doc1', title: '制度汇编' }],
        processList: [{ id: 'p1', name: '请假流程' }],
        personList: [{ id: 'u1', name: '张三', mobile: '13800000000', email: 'a@b.com', category: '人员' }],
      },
    })
    expect(rows.filter((r) => r._from === '全局').length).toBe(1)
    expect(rows.filter((r) => r._from === '文档').length).toBe(1)
    expect(rows.filter((r) => r._from === '流程').length).toBe(1)
    const org = rows.filter((r) => r._from === '组织')
    expect(org.length).toBe(1)
    const keys = detailEntriesFn(src)(org[0]!).map((e) => e[0])
    expect(keys).not.toContain('mobile')
    expect(keys).not.toContain('email')
  })

  it('反证①：删掉 docList 的整行解包后三域判定失守', () => {
    const broken = lines.filter((l) => !l.includes('env.docList')).join('\n')
    expect(broken).not.toBe(src)
    expect(hasDomain(src, 'docList', '文档')).toBe(true)
    expect(hasDomain(broken, 'docList', '文档')).toBe(false)
  })

  it('反证②：全局展开条件改成其他值后 R512 与 R70 的锚点同时失守', () => {
    const anchor = "r._from === '全局'"
    const mutated = tpl.split(anchor).join("r._from === '其他'")
    expect(mutated).not.toBe(tpl)
    expect(r70WouldPass(tpl)).toBe(true)
    expect(r70WouldPass(mutated)).toBe(false)
    expect(mutated).not.toContain(anchor)
    // 实算：R70:102 锁的正是该字面量
    expect(r70).toContain('expect(tpl).toContain("r._from === \'全局\'")')
  })

  it('反证③：删掉 PII 过滤后 mobile/email 泄漏', () => {
    const body = bodyOf(src, 'function detailEntries(r: Row)')
    const mutated = body.replace('.filter(([key]) => !/^(?:mobile|email)$/i.test(key))', '')
    expect(mutated).not.toBe(body)
    const Fn = Object.getPrototypeOf(function () {}).constructor
    const leak = new Fn('r', mutated) as (r: Record<string, unknown>) => Array<[string, unknown]>
    const keys = leak({ mobile: '13800000000', email: 'a@b.com' }).map((e) => e[0])
    expect(keys).toContain('mobile')
    expect(keys).toContain('email')
  })
})
