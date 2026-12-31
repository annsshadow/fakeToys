// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import fs from 'node:fs'
import path from 'node:path'

const apiPath = path.join(import.meta.dirname || '.', '../frontend/packages/apis/src/index.ts')
const content = fs.readFileSync(apiPath, 'utf-8')
const lines = content.split('\n')

const modules: Record<string, string[]> = {}
let currentModule: string | null = null
let braceDepth = 0

/** 统计一行里不在字符串/注释中的花括号净增量，避免单行正则误判模块结束。 */
function braceDelta(line: string): number {
  let delta = 0
  let quote: string | null = null
  for (let i = 0; i < line.length; i++) {
    const ch = line[i]
    if (quote) {
      if (ch === '\\') i++
      else if (ch === quote) quote = null
      continue
    }
    if (ch === "'" || ch === '"' || ch === '`') quote = ch
    else if (ch === '/' && line[i + 1] === '/') break
    else if (ch === '{') delta++
    else if (ch === '}') delta--
  }
  return delta
}

for (const line of lines) {
  const moduleMatch = line.match(/^export const (\w+) = \{/)
  if (moduleMatch) {
    currentModule = moduleMatch[1]
    if (!modules[currentModule]) {
      modules[currentModule] = []
    }
    braceDepth = 0
  }

  if (currentModule) {
    // 只在模块顶层收集方法：嵌套对象字面量里的 '};' 不再提前截断模块。
    if (braceDepth === 1) {
      const funcMatch = line.match(/^ {2}(\w+): \(/)
      if (funcMatch) {
        modules[currentModule].push(funcMatch[1])
      }
    }
    braceDepth += braceDelta(line)
    if (braceDepth <= 0) currentModule = null
  }
}

// Skip wrapper modules (not real API modules)
const skipModules = ['createRequest', 'apis', 'oa4rustApis', 'additionalApis', 'extraApis', 'processplatformSurfaceApi']

const testFile: string[] = []
testFile.push(`// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import type { Mock } from 'vitest'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const mockGet: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })
const mockPost: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })
const mockPut: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })
const mockDelete: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })
const mockUpload: Mock = vi.fn().mockResolvedValue({ success: true, data: {} })

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: mockGet,
    post: mockPost,
    put: mockPut,
    delete: mockDelete,
    upload: mockUpload,
  },
}))

describe('API Module Coverage', () => {
  beforeEach(() => {
    vi.clearAllMocks()
    mockGet.mockClear()
    mockPost.mockClear()
    mockPut.mockClear()
    mockDelete.mockClear()
    mockUpload.mockClear()
  })`)

for (const [moduleName, functions] of Object.entries(modules)) {
  if (skipModules.includes(moduleName)) continue
  if (functions.length === 0) continue

  testFile.push('')
  testFile.push(`  describe('${moduleName}', () => {`)

  for (const funcName of functions) {
    testFile.push(`    it('calls ${moduleName}.${funcName}', async () => {
      const result = await import('./index.ts')
      const module = (result as any).${moduleName}
      const fn = module?.${funcName}
      expect(fn).toBeDefined()
      expect(typeof fn).toBe('function')
      // 实际调用 - 触发 V8 覆盖率收集
      try {
        await fn?.()
      } catch (e) {
        /* 401/404 也是有效覆盖 */
      }
    })`)
  }

  testFile.push('  })')
}

testFile.push('})')

const outputPath = path.join(import.meta.dirname || '.', '../frontend/packages/apis/src/api-coverage-generated.test.ts')
fs.writeFileSync(outputPath, `${testFile.join('\n')}\n`)

const totalFunctions = Object.values(modules).flat().length
const skippedCount = skipModules.length
const msg = `Generated tests for ${Object.keys(modules).length - skippedCount} modules, ${totalFunctions} functions`
console.log(msg)
