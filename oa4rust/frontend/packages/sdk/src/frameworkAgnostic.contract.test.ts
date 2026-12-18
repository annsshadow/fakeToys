// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * sdk 主入口零框架守卫（C10 批次2）。
 *
 * `@oa4rust/sdk` 根入口只允许框架无关的 core；Vue 绑定必须走 `@oa4rust/sdk/vue`。
 * 注入一个 `import 'vue'` 到主入口（或它传递到的文件）必须让本用例变红。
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

/** 传递链上所有框架 import（file → spec）。 */
function frameworkImports(entry: string): string[] {
  const leaks: string[] = []
  for (const file of transitiveFiles(entry)) {
    for (const match of readFileSync(file, 'utf8').matchAll(IMPORT_RE)) {
      const spec = match[1]
      if (FORBIDDEN.some((name) => spec === name || spec.startsWith(`${name}/`))) {
        leaks.push(`${file.replace(SRC, 'sdk/src')} → ${spec}`)
      }
    }
  }
  return leaks
}

describe('@oa4rust/sdk 主入口框架无关', () => {
  it('index.ts 的传递 import 链不含 vue / pinia / vue-router / vue-i18n', () => {
    expect(transitiveFiles(resolve(SRC, 'index')).size).toBeGreaterThan(1)
    expect(frameworkImports(resolve(SRC, 'index'))).toEqual([])
  })

  it('正对照：./vue 子入口确实带框架（守卫不是恒真）', () => {
    expect(frameworkImports(resolve(SRC, 'vue')).length).toBeGreaterThan(0)
  })
})
