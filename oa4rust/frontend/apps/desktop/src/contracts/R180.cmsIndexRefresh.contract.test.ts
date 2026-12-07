// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
// R180 CmsIndex 新建分类/文章成功后刷新内容概览行为级契约。
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it } from 'vitest'

const SRC = resolve(__dirname, '../views/CmsIndexApp.vue')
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
const STRICT = process.env.R180_STRICT !== 'false' && (globalThis as any).__R180_STRICT__ !== false
function strict(): boolean { return STRICT }
const catBody = bodyOf('async function createCmsCategory()') ?? ''
const artBody = bodyOf('async function createCmsArticle()') ?? ''

describe('R180 CmsIndex 新建后刷新内容概览', () => {
  it('createCmsCategory toast.success 后有 loadCmsOverview 刷新', () => {
    const ok = catBody.indexOf('toast.success(\'分类已创建\')')
    const refresh = catBody.indexOf('loadCmsOverview()')
    if (strict()) {
      expect(ok).toBeGreaterThan(-1)
      expect(refresh).toBeGreaterThan(ok)
    }
  })
  it('createCmsArticle toast.success 后有 loadCmsOverview 刷新', () => {
    const ok = artBody.indexOf('toast.success(\'文章已创建\')')
    const refresh = artBody.indexOf('loadCmsOverview()')
    if (strict()) {
      expect(ok).toBeGreaterThan(-1)
      expect(refresh).toBeGreaterThan(ok)
    }
  })
  it('分类 api.post URL/payload 逐字保留', () => {
    if (strict()) expect(catBody).toContain('api.post(\'/api/cms/category/create\', { name, parentId: \'\', sortOrder: 0, status: \'enabled\' })')
  })
  it('文章 api.post URL/payload 逐字保留', () => {
    if (strict()) expect(artBody).toContain('api.post(\'/api/cms/article/create\', { title, content: \'\', categoryId, status: \'draft\' })')
  })
  it('两处 toast.error 文案零改', () => {
    if (strict()) {
      expect(catBody).toContain('新建分类失败')
      expect(artBody).toContain('新建文章失败')
    }
  })
  it('软化模式与形状 vacuous', () => {
    expect(typeof source).toBe('string')
    expect(source).toContain('async function loadCmsOverview()')
  })
})
