// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/** R352 契约（单来源收敛）：H5 search.vue 全局信封解包，bodyOf + new AsyncFn 真执行。 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, './search.vue'), 'utf8')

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

interface Ctx {
  keyword: { value: string }
  loading: { value: boolean }
  searched: { value: boolean }
  searchError: { value: string }
  rows: { value: Array<Record<string, unknown>> }
  calls?: string[]
}

function makeCtx(kw: string): Ctx {
  return { keyword: { value: kw }, loading: { value: false }, searched: { value: false }, searchError: { value: '' }, rows: { value: [] } }
}

function loadErr(label: string, error: unknown): string {
  const msg = (error as { message?: string })?.message ?? '未知错误'
  return label + '：' + msg
}

async function runSearch(gResp: unknown, kw: string): Promise<Ctx> {
  const ctx = makeCtx(kw)
  const calls: string[] = []
  const searchApi = {
    global: async (k: string): Promise<unknown> => { calls.push('G:' + k); return gResp },
  }
  const fn = new AsyncFn(
    'keyword', 'loading', 'searched', 'searchError', 'rows', 'searchApi', 'describeLoadError', doBody,
  )
  await fn(ctx.keyword, ctx.loading, ctx.searched, ctx.searchError, ctx.rows, searchApi, loadErr)
  Object.assign(ctx, { calls })
  return ctx
}

describe('R352 search.vue 全局信封解包契约（单来源）', () => {
  it('全局双层信封 designList+viewList 解包为行并加 _from=全局', async () => {
    const g = { data: { key: 'a', designList: [{ id: 'g1' }, { id: 'g2' }, { id: 'g3' }], viewList: [{ id: 'v1' }] } }
    const ctx = await runSearch(g, 'a')
    expect(ctx.rows.value.length, '3 design + 1 view').toBe(4)
    expect(ctx.rows.value.filter((r) => r._from === '全局').length).toBe(4)
    expect(ctx.searchError.value).toBe('')
  })

  it('designList/viewList 缺失或坏数据不崩溃，rows 为空且无错误', async () => {
    const ctx = await runSearch({ data: { designList: null, viewList: 'bad' } }, 'x')
    expect(ctx.rows.value.length).toBe(0)
    expect(ctx.searchError.value).toBe('')
  })

  it('全局请求失败时 searchError 可见且无 .map 报错', async () => {
    const ctx = makeCtx('a')
    const searchApi = {
      global: async (): Promise<unknown> => { throw new Error('网络超时') },
    }
    const fn = new AsyncFn(
      'keyword', 'loading', 'searched', 'searchError', 'rows', 'searchApi', 'describeLoadError', doBody,
    )
    await fn(ctx.keyword, ctx.loading, ctx.searched, ctx.searchError, ctx.rows, searchApi, loadErr)
    expect(ctx.rows.value.length).toBe(0)
    expect(ctx.searchError.value).toContain('全局检索失败')
    expect(ctx.searchError.value).not.toContain('.map is not a function')
  })

  it('来源都空：rows=[] 且无错误（空态不被错误掩盖）', async () => {
    const ctx = await runSearch({ data: { designList: [], viewList: [] } }, 'nope')
    expect(ctx.rows.value.length).toBe(0)
    expect(ctx.searchError.value).toBe('')
  })

  it('端点关键词参数不变且解包后无 .map 错误', async () => {
    const ctx = await runSearch({ data: { designList: [{ id: 'g1' }], viewList: [] } }, '  a  ')
    expect(ctx.searchError.value).not.toContain('.map')
    expect(ctx.calls).toEqual(['G:a'])
    expect(src).toContain('searchApi.global(')
    expect(src).not.toContain('searchApi.bbsSubject(')
  })

  it('写读链保护：try/catch/失败提示/空态模板仍在，论坛深链已裁撤', () => {
    expect(src).toContain("searchError.value = describeLoadError('全局检索失败', error)")
    expect(src).toContain('未找到结果')
    expect(src).not.toContain('/pages/bbs/topic?id=')
  })
})
