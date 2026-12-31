// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { MECHANISM_EMPTY as enemyEmpty } from '@/enemyMechanicsText'
import { MECHANISM_EMPTY as gemEmpty } from '@/gemMechanicsText'
import { MECHANISM_EMPTY as levelEmpty } from '@/levelMechanicsText'
import { MECHANISM_EMPTY as reactionEmpty } from '@/reactionMechanicsText'
import { MECHANISM_EMPTY as skillEmpty } from '@/skillMechanicsText'

const SRC = resolve(__dirname, '../src')
const read = (name: string) => readFileSync(resolve(SRC, name), 'utf-8')

// #551（LAI4-01）：MECHANISM_EMPTY 只能有一份字面量定义，其余模块从规范源再导出。
describe('#551 MECHANISM_EMPTY 单一规范源', () => {
  it('5 个模块导出的 MECHANISM_EMPTY 严格相等且等于破折号', () => {
    for (const v of [enemyEmpty, gemEmpty, levelEmpty, reactionEmpty, skillEmpty]) {
      expect(v).toBe(enemyEmpty)
      expect(v).toBe('—')
    }
  })

  it('admin/src 下只有 enemyMechanicsText.ts 存在字面量定义，其余 4 个模块从规范源再导出', () => {
    const files = ['enemyMechanicsText.ts', 'gemMechanicsText.ts', 'levelMechanicsText.ts', 'reactionMechanicsText.ts', 'skillMechanicsText.ts']
    const defs = files.filter((f) => /export\s+const\s+MECHANISM_EMPTY\s*=/.test(read(f)))
    expect(defs).toEqual(['enemyMechanicsText.ts'])
    for (const f of files.slice(1)) {
      const src = read(f)
      expect(src).toMatch(/import\s*\{\s*MECHANISM_EMPTY\s*\}\s*from\s*['"]@\/enemyMechanicsText['"]/)
      expect(src).toMatch(/export\s*\{\s*MECHANISM_EMPTY\s*\}/)
    }
    for (const f of ['compositeMechanicsText.ts', 'chapterMechanicsText.ts', 'levelChapterText.ts']) {
      expect(read(f)).toMatch(/import\s*\{\s*MECHANISM_EMPTY\s*\}\s*from\s*['"]@\/enemyMechanicsText['"]/)
    }
  })
})
