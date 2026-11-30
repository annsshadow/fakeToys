// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import ts from 'typescript'
import { describe, expect, it } from 'vitest'

const NL = String.fromCharCode(10)
const VIEW = resolve(import.meta.dirname, 'HotpicApp.vue')
const BACKEND_LIB = resolve(import.meta.dirname, '../../../../../backend/crates/hotpic_core_entity/src/lib.rs')
const SRC = readFileSync(VIEW, 'utf-8')

function extractDoSearch(src: string): string {
  const start = src.indexOf('async function doSearch()')
  if (start < 0) throw new Error('doSearch not found')
  const end = src.indexOf(NL + '}', start)
  if (end < 0) throw new Error('doSearch end not found')
  const body = src.slice(start, end + 2)
  if (!body.startsWith('async function doSearch()') || !body.trimEnd().endsWith('}')) {
    throw new Error('bad extraction')
  }
  return body
}

function compileDoSearch(src: string): string {
  return ts.transpileModule(src, {
    compilerOptions: { target: ts.ScriptTarget.ES2020, module: ts.ModuleKind.None },
  }).outputText
}

type Row = { id: string; application: string; infoId: string; title: string; base64: string }
const backendRows: Row[] = [
  { id: '1', application: 'a', infoId: 'x1', title: 'Alpha Post', base64: '' },
  { id: '2', application: 'a', infoId: 'x2', title: 'beta news', base64: '' },
  { id: '3', application: 'b', infoId: 'x3', title: 'ALPHA again', base64: '' },
]

async function runDoSearch(kw: string, rows: Row[]) {
  const js = compileDoSearch(extractDoSearch(SRC))
  const keyword = { value: kw }
  const items = { value: [] as Row[] }
  const loading = { value: false }
  const loadError = { value: '' }
  const api = { get: async (_url: string) => ({ data: rows }) }
  const fn = new Function(
    'api',
    'keyword',
    'items',
    'loading',
    'loadError',
    'describeListError',
    js + NL + 'return doSearch;',
  )(api, keyword, items, loading, loadError, (s: string) => s)
  await fn()
  return { items: items.value, keyword, loading, loadError }
}

describe('R658b HotpicApp doSearch keyword 本地过滤契约', () => {
  it('T1 源码锚点：doSearch 提取可执行且命中端点', () => {
    const fnSrc = extractDoSearch(SRC)
    expect(fnSrc).toContain('async function doSearch()')
    expect(fnSrc).toContain('/api/hotpic/core/entity/list')
    expect(() => compileDoSearch(fnSrc)).not.toThrow()
  })

  it('T2 keyword 空：保留后端全量三行', async () => {
    const { items } = await runDoSearch('', backendRows)
    expect(items.length).toBe(3)
  })

  it('T3 keyword 命中：仅保留 title 含关键词的行', async () => {
    const { items } = await runDoSearch('alpha', backendRows)
    expect(items.length).toBe(2)
    expect(items.every((r) => r.title.toLowerCase().includes('alpha'))).toBe(true)
  })

  it('T4 大小写不敏感：ALPHA 与 alpha 结果一致', async () => {
    const { items } = await runDoSearch('ALPHA', backendRows)
    expect(items.length).toBe(2)
    expect(items.map((r) => r.id).sort()).toEqual(['1', '3'])
  })

  it('T5 不匹配：返回空数组', async () => {
    const { items } = await runDoSearch('zzz-not-exist', backendRows)
    expect(items.length).toBe(0)
  })

  it('T6 源码守卫：修复后 doSearch 读取 keyword 并对 title 过滤', () => {
    const fnSrc = extractDoSearch(SRC)
    expect(fnSrc).toContain('keyword.value')
    expect(fnSrc).toContain('toLowerCase')
    expect(fnSrc).toContain('title')
  })

  it('T7 据实披露：后端 list 五键无热标志，缺陷2属数据面本轮不修', () => {
    const backend = readFileSync(BACKEND_LIB, 'utf-8')
    expect(backend).toContain('infoId')
    expect(backend).not.toMatch(/isHot|isCream|is_hot|is_cream/)
  })
})
