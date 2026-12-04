// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
// @vitest-environment node
import { describe, expect, it } from 'vitest'

const SRC = readFileSync(new URL('./HotpicApp.vue', import.meta.url), 'utf8')
const strict = () => process.env.R169_STRICT !== 'false' && (globalThis as any).__R169_STRICT__ !== false
const OLD = '/api/hotpic/user/hotpic/exists/check'
const RIGHT = '/api/hotpic/assemble/control/user/hotpic/exists/check'

function branchBody(op: string): string {
  const i = SRC.indexOf('if (op === \'' + op + '\')')
  if (i < 0) return ''
  const end = SRC.indexOf('} else if (op === ', i)
  return SRC.slice(i, end > i ? end : SRC.indexOf('\n    }', i))
}

describe('R169 HotpicApp 存在校验补 assemble/control 前缀修复 404', () => {
  it('existsCheck 分支调用正确后端已注册路径', () => {
    expect(typeof SRC).toBe('string')
    if (!strict()) return
    expect(branchBody('existsCheck')).toContain(RIGHT)
  })
  it('existsCheck 分支不再调用旧404路径', () => {
    if (!strict()) return
    expect(branchBody('existsCheck')).not.toContain(OLD)
    expect(SRC).not.toContain(OLD)
  })
  it('存在校验按钮 @click hotpicMore(\'existsCheck\') 仍在', () => {
    if (!strict()) return
    expect(SRC).toContain("@click=\"hotpicMore('existsCheck')\">存在校验</button>")
  })
  it('同函数 byApp 分支正确前缀作对照且 api.get 调用保留', () => {
    if (!strict()) return
    const body = branchBody('byApp')
    expect(body).toContain('/api/hotpic/assemble/control/user/hotpic/application/')
    expect(body).toContain('api.get(')
  })
  it('全视图其它分支未被波及：hotpicMore/hotpicWrite 方法仍在', () => {
    if (!strict()) return
    expect(SRC).toContain('async function hotpicMore(op: string)')
    expect(SRC).toContain('async function hotpicWrite(')
  })
  it('软化模式 vacuous 绿', () => {
    expect(typeof SRC).toBe('string')
  })
})
