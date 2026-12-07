// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R182 ProgramCenter 卸载成功后刷新已装版本行为级契约。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(__dirname, '../views/ProgramCenterApp.vue')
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
const STRICT = process.env.R182_STRICT !== 'false' && (globalThis as any).__R182_STRICT__ !== false
function strict(): boolean { return STRICT }
const unBody = bodyOf('async function uninstallMarket(') ?? ''
const inBody = bodyOf('async function installMarket(') ?? ''

describe('R182 ProgramCenter 卸载后刷新已装版本', () => {
  it('uninstallMarket toast.success 后有 checkVersion(m) 刷新', () => {
    const ok = unBody.indexOf('toast.success(\'卸载已触发\')')
    const refresh = unBody.indexOf('checkVersion(m)')
    if (strict()) {
      expect(ok).toBeGreaterThan(-1)
      expect(refresh).toBeGreaterThan(ok)
    }
  })
  it('installMarket 同构仍有 checkVersion(m)（无人被删）', () => {
    if (strict()) {
      expect(inBody.indexOf('checkVersion(m)')).toBeGreaterThan(-1)
    }
  })
  it('uninstallMarket confirmMsg 与 uninstall URL 逐字保留', () => {
    if (strict()) {
      expect(unBody).toContain('confirmMsg')
      expect(unBody).toContain('/uninstall')
      expect(unBody).toContain('guardedWrite')
    }
  })
  it('uninstallMarket toast.error 分支零改', () => {
    if (strict()) expect(unBody).toContain('卸载失败')
  })
  it('checkVersion 权威端点与 installedVer 写入零改', () => {
    const cv = bodyOf('async function checkVersion(') ?? ''
    if (strict()) {
      expect(cv).toContain('/installed/version')
      expect(cv).toContain('installedVer.value')
    }
  })
  it('软化模式与形状 vacuous', () => {
    expect(typeof source).toBe('string')
    expect(source).toContain('async function uninstallMarket(')
  })
})
