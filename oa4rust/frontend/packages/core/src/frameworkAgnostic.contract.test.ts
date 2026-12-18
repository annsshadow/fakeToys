// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 框架无关性的可证伪契约（C10 批次1）。
 *
 * @oa4rust/core 的**全部源文件及其传递 import 链**不得引用 vue / pinia /
 * vue-router / vue-i18n：mobile（uni-app，vue 3.4.21）与 Node 脚本只依赖这一层。
 *
 * 注入一个假的 `import { ref } from 'vue'`（见 note 的 RED→GREEN 原文）必须让本用例变红。
 */

import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { describe, expect, it } from 'vitest'

const SRC = dirname(fileURLToPath(import.meta.url))
const FORBIDDEN = ['vue', 'pinia', 'vue-router', 'vue-i18n']
const IMPORT_RE = /(?:from|import)\s+['"]([^'"]+)['"]/g

/** 从 entry 出发沿相对 import 收集全部本地文件（传递链）。 */
function transitiveFiles(entry: string, seen = new Set<string>()): Set<string> {
  const path = entry.endsWith('.ts') ? entry : `${entry}.ts`
  if (seen.has(path)) return seen
  let source: string
  try {
    source = readFileSync(path, 'utf8')
  } catch {
    return seen
  }
  seen.add(path)
  for (const match of source.matchAll(IMPORT_RE)) {
    const spec = match[1]
    if (!spec.startsWith('.')) continue
    transitiveFiles(resolve(dirname(path), spec), seen)
  }
  return seen
}

describe('@oa4rust/core 框架无关', () => {
  it('传递 import 链不含 vue / pinia / vue-router / vue-i18n', () => {
    const files = transitiveFiles(resolve(SRC, 'index'))
    expect(files.size).toBeGreaterThan(1)
    const leaks: string[] = []
    for (const file of files) {
      const source = readFileSync(file, 'utf8')
      for (const match of source.matchAll(IMPORT_RE)) {
        const spec = match[1]
        if (FORBIDDEN.some((name) => spec === name || spec.startsWith(`${name}/`))) {
          leaks.push(`${file.replace(SRC, 'core/src')} → ${spec}`)
        }
      }
    }
    expect(leaks).toEqual([])
  })
})
