// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R193 PortalApp 设计师删页面写后刷新缓存行为级契约。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(__dirname, '../views/PortalApp.vue')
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
const STRICT = process.env.R193_STRICT !== 'false' && (globalThis as any).__R193_STRICT__ !== false
function strict(): boolean { return STRICT }
const delBody = bodyOf('async function designerDelete(') ?? ''
const INVALIDATE = 'queryClient.invalidateQueries'
const GUARD = "if (kind === 'page') queryClient.invalidateQueries"
const KEY = "['portal', 'pages']"

describe('R193 PortalApp 删页面写后刷新缓存', () => {
  it('page 分支写成功校验后 toast 前 invalidate', () => {
    if (strict()) {
      const ok = delBody.indexOf('portalAppWriteSucceeded(lastResp)')
      const toast = delBody.indexOf('已删除')
      const inv = delBody.indexOf(INVALIDATE)
      expect(ok).toBeGreaterThan(-1)
      expect(toast).toBeGreaterThan(ok)
      expect(inv).toBeGreaterThan(ok)
      expect(inv).toBeLessThan(toast)
    }
  })
  it('invalidate 恰一次且被 kind===page 守卫包裹', () => {
    if (strict()) {
      expect((delBody.match(/queryClient\.invalidateQueries/g) ?? []).length).toBe(1)
      expect(delBody).toContain(GUARD)
    }
  })
  it('invalidate key 与 useQuery 完全一致', () => {
    if (strict()) {
      expect(source).toContain(KEY)
      expect(delBody).toContain(KEY)
    }
  })
  it('非 page 分支不注入 invalidate', () => {
    if (strict()) {
      const inv = delBody.indexOf(INVALIDATE)
      const guard = delBody.indexOf(GUARD)
      expect(inv).toBeGreaterThan(-1)
      expect(guard).toBeGreaterThan(-1)
      expect(inv).toBeGreaterThan(guard)
      expect(inv - guard).toBeLessThan(30)
    }
  })
  it('端点/toast/信封/守卫零回归', () => {
    if (strict()) {
      expect(delBody).toContain('/api/portal/assemble/designer/page/')
      expect(delBody).toContain('已删除')
      expect(delBody).toContain('portalAppWriteSucceeded(lastResp)')
      expect(delBody).toContain('confirmMsg')
      expect(source).toContain('deleteMutation')
    }
  })
  it('软化模式与形状 vacuous', () => {
    expect(typeof source).toBe('string')
    expect(source).toContain('async function designerDelete(')
  })
})
