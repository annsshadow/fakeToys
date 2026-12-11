// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * SFC 注释头契约：Vue 单文件组件首行必须是合法 <!-- 注释。
 * 曾出现 <-- Copyright ... --> 的畸形头（team/review），模板编译器不报错但语义错误。
 */
import { readdirSync, readFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

function vueFiles(dir: string): string[] {
  const out: string[] = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) out.push(...vueFiles(full))
    else if (entry.name.endsWith('.vue')) out.push(full)
  }
  return out
}

describe('SFC 注释头', () => {
  it('所有 .vue 首行都不是畸形 <-- 注释', () => {
    const files = vueFiles(resolve(import.meta.dirname))
    expect(files.length).toBeGreaterThan(10)
    for (const file of files) {
      const first = readFileSync(file, 'utf8').split('\n')[0]
      expect(first, file).not.toMatch(/^<--(?!-)/)
    }
  })
})
