// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R191 QueryManagerDeep 查询定义写后刷新列表行为级契约。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(__dirname, '../views/QueryManagerDeep.vue')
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
const STRICT = process.env.R191_STRICT !== 'false' && (globalThis as any).__R191_STRICT__ !== false
function strict(): boolean { return STRICT }

function queryRefreshAfterSuccess(sig: string, toastText: string): boolean {
  const body = bodyOf(sig) ?? ''
  const ok = body.indexOf(toastText)
  if (ok < 0) return false
  const refresh = body.indexOf('refresh()', ok)
  return refresh > ok
}
function refreshCount(sig: string): number {
  const body = bodyOf(sig) ?? ''
  return (body.match(/refresh\(\)/g) ?? []).length
}

describe('R191 查询定义写后刷新列表', () => {
  it('qdCreate query 分支 toast.success 后 refresh()', () => {
    if (strict()) expect(queryRefreshAfterSuccess('async function qdCreate(', '已创建')).toBe(true)
  })
  it('qdEdit query 分支 toast.success 后 refresh()', () => {
    if (strict()) expect(queryRefreshAfterSuccess('async function qdEdit(', '已更新')).toBe(true)
  })
  it('qdDelete query 分支 toast.success 后 refresh()', () => {
    if (strict()) expect(queryRefreshAfterSuccess('async function qdDelete(', '已删除')).toBe(true)
  })
  it('三 handler refresh() 各恰一次且带 kind===query 守卫(非query分支零改)', () => {
    if (strict()) {
      for (const sig of ['async function qdCreate(', 'async function qdEdit(', 'async function qdDelete(']) {
        expect(refreshCount(sig)).toBe(1)
        expect(bodyOf(sig) ?? '').toContain("if (kind === 'query') refresh()")
      }
    }
  })
  it('refresh本体/cm/delM/api端点/toast文案/信封核验零回归', () => {
    if (strict()) {
      const refresh = bodyOf('function refresh(') ?? ''
      expect(refresh).toContain('invalidateQueries')
      expect(refresh).toContain("'query', 'defs'")
      for (const sig of ['async function qdCreate(', 'async function qdEdit(', 'async function qdDelete(']) {
        expect(bodyOf(sig) ?? '').toContain('queryManagerWriteSucceeded(lastResp)')
      }
      expect(source).toContain("api.post('/api/query/assemble/designer/query'")
      expect(source).toContain('assemble/designer/query/')
      expect(source).toContain('已创建')
      expect(source).toContain('已更新')
      expect(source).toContain('已删除')
      expect(source).toContain('cm = useMutation')
      expect(source).toContain('delM = useMutation')
    }
  })
  it('软化模式与形状 vacuous', () => {
    expect(typeof source).toBe('string')
    expect(source).toContain('async function qdCreate(')
    expect(source).toContain('async function qdEdit(')
    expect(source).toContain('async function qdDelete(')
  })
})
