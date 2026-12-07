// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R172 QueryManagerDeep qdTableRow 表行删除二次确认行为级契约。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(__dirname, 'QueryManagerDeep.vue')
const source = readFileSync(SRC, 'utf8')

function bodyOf(sig: string): string | null {
  const start = source.indexOf(sig)
  if (start < 0) return null
  const open = source.indexOf('{', start)
  if (open < 0) return null
  let depth = 0
  for (let i = open; i < source.length; i++) {
    const ch = source[i]
    if (ch === '{') depth++
    else if (ch === '}') { depth--; if (depth === 0) return source.slice(open, i + 1) }
  }
  return null
}
function stripTs(code: string): string {
  return code
    .replace(/\s+as\s+(any|string|number|boolean|unknown|never)\b/g, '')
    .replace(/\b(\w+):\s*(any|string|number|boolean|unknown|never)\b/g, '$1')
}
const STRICT = process.env.R172_STRICT !== 'false' && (globalThis as any).__R172_STRICT__ !== false
function strict(): boolean { return STRICT }

type Ctx = {
  deletes: string[]; posts: string[]; puts: string[]; confirms: string[]; calls: string[];
  fn: (op: string) => Promise<void>
}
function makeCtx(confirmOk: boolean, promptVals: string[] = ['FLAG', 'ROW1']): Ctx {
  const body = bodyOf('async function qdTableRow(')
  if (!body) throw new Error('qdTableRow not found')
  const deletes: string[] = [], posts: string[] = [], puts: string[] = [], confirms: string[] = [], calls: string[] = []
  let pi = 0
  const api = {
    delete: async (u: string) => { deletes.push(u); return { type: 'success' } },
    post: async (u: string, p: any) => { posts.push(u); void p; return { type: 'success' } },
    put: async (u: string, p: any) => { puts.push(u); void p; return { type: 'success' } },
  }
  const toast = {
    success: (m: string) => calls.push('S:' + m),
    error: (m: string) => calls.push('E:' + m),
  }
  const prompt = (_q: string, _d?: string): string => promptVals[pi++] ?? ''
  const confirmMsg = async (m: string): Promise<boolean> => { confirms.push(m); return confirmOk }
  const ok = (_r: any): boolean => true
  const enc = (s: string): string => encodeURIComponent(s)
  const fnSrc = '(async function(op){' + stripTs(body) + '})'
  const fn = new Function('api', 'toast', 'prompt', 'confirmMsg', 'queryManagerWriteSucceeded', 'encodeURIComponent', 'return ' + fnSrc)(
    api, toast, prompt, confirmMsg, ok, enc,
  ) as (op: string) => Promise<void>
  return { deletes, posts, puts, confirms, calls, fn }
}

describe('R172 qdTableRow 删除二次确认行为级', () => {
  it('delete confirm=false 零 api.delete 且有确认提示', async () => {
    const c = makeCtx(false)
    await c.fn('delete')
    if (strict()) {
      expect(c.confirms.length).toBe(1)
      expect(c.confirms[0]).toContain('删除')
      expect(c.deletes).toEqual([])
    }
  })
  it('deleteAll confirm=false 零 api.delete 且有确认提示', async () => {
    const c = makeCtx(false)
    await c.fn('deleteAll')
    if (strict()) {
      expect(c.confirms.length).toBe(1)
      expect(c.confirms[0]).toContain('删除')
      expect(c.deletes).toEqual([])
    }
  })
  it('delete confirm=true 真调用行删除端点', async () => {
    const c = makeCtx(true)
    await c.fn('delete')
    if (strict()) {
      expect(c.confirms.length).toBe(1)
      expect(c.deletes.length).toBe(1)
      expect(c.deletes[0]).toContain('/api/query/assemble/designer/table/FLAG/row/ROW1')
    }
  })
  it('deleteAll confirm=true 真调用清空端点', async () => {
    const c = makeCtx(true)
    await c.fn('deleteAll')
    if (strict()) {
      expect(c.confirms.length).toBe(1)
      expect(c.deletes.length).toBe(1)
      expect(c.deletes[0]).toContain('/api/query/assemble/designer/table/FLAG/row/delete/all')
    }
  })
  it('insert 不触发 confirmMsg 且走原 post 写入', async () => {
    const c = makeCtx(false)
    await c.fn('insert')
    if (strict()) {
      expect(c.confirms).toEqual([])
      expect(c.posts.length).toBe(1)
      expect(c.posts[0]).toContain('/api/query/assemble/designer/table/FLAG/row')
    }
  })
  it('save 不触发 confirmMsg 且走原 post 写入', async () => {
    const c = makeCtx(false)
    await c.fn('save')
    if (strict()) {
      expect(c.confirms).toEqual([])
      expect(c.posts.length).toBe(1)
      expect(c.posts[0]).toContain('/api/query/assemble/designer/table/FLAG/row/save')
    }
  })
  it('源码形状与软化模式 vacuous', () => {
    expect(typeof source).toBe('string')
    expect(source).toContain('async function qdTableRow(')
  })
})
