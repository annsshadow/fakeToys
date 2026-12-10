// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R533：文档页栏目选择器与栏目名展示契约。
 * 正向：下拉含「不指定栏目」、选项来自栏目列表、列表/详情显示栏目名、提交仍发 categoryId、失败可降级。
 * 反证：直出 UUID、下拉缺「不指定」项、丢失 categoryId 提交等变异必须让守卫失守。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({ calls: [] as Array<{ verb: string; path: string }> }))
vi.mock('@oa4rust/sdk', () => {
  class ApiError extends Error {
    constructor(message: string, public status?: number, public payload?: unknown) { super(message); this.name = 'ApiError' }
  }
  const ok = (data: unknown) => ({ type: 'success', data, message: '', count: 0, size: 0, position: 0 })
  return {
    ApiError,
    extractErrorMessage: (response: any) => String(response?.message ?? response?.prompt ?? ''),
    useSession: () => ({ state: { user: null } }),
    api: {
      get: (path: string) => { H.calls.push({ verb: 'get', path }); return Promise.resolve(ok([])) },
      post: () => Promise.resolve(ok({})),
      put: () => Promise.resolve(ok({})),
      delete: () => Promise.resolve(ok({})),
      upload: () => Promise.resolve(ok({})),
    },
  }
})

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentDocumentsView.vue')
const SOURCE = readFileSync(VIEW, 'utf8')

function lineWith(src: string, predicate: (line: string) => boolean): string {
  return src.split('\n').find(predicate) ?? ''
}
const listCategoryCell = (src: string): string => lineWith(src, (l) => l.includes('{{ String(d.') && l.includes('category'))
const detailCategoryLine = (src: string): string => lineWith(src, (l) => l.includes('<dt>栏目</dt>'))

function pickerGuard(src: string): boolean {
  return /<select[^>]*id="doc-category"/.test(src) && src.includes('<option value="">不指定栏目</option>') && src.includes('v-for="c in columnOptions"')
}
function listColumnGuard(src: string): boolean {
  const cell = listCategoryCell(src)
  return /String\(d\.category_name/.test(cell) && !/category_id|categoryId/.test(cell)
}
function detailGuard(src: string): boolean {
  const line = detailCategoryLine(src)
  return /String\(documentDetail\.categoryName/.test(line) && !/\{\{\s*String\(documentDetail\.categoryId/.test(line) && line.includes('documentDetail.categoryId')
}
function submitGuard(src: string): boolean {
  return (src.match(/categoryId: formCategory\.value\.trim\(\)/g) ?? []).length === 2
}
function fallbackGuard(src: string): boolean {
  return src.includes('v-if="!columnOptionsFailed"') && src.includes('<input id="doc-category"') && src.includes('栏目列表加载失败')
}

beforeEach(() => { H.calls.length = 0 })

describe('R533 文档栏目选择器与栏目名展示', () => {
  it('① 新建/编辑的栏目字段是下拉，首项为「不指定栏目」空值项，选项来自 columnOptions', () => {
    expect(pickerGuard(SOURCE)).toBe(true)
    const pickerSelectAt = SOURCE.search(/<select[^>]*id="doc-category"/)
    const emptyOptionAt = SOURCE.indexOf('<option value="">不指定栏目</option>')
    const loopAt = SOURCE.indexOf('v-for="c in columnOptions"')
    expect(pickerSelectAt).toBeGreaterThanOrEqual(0)
    expect(emptyOptionAt, '「不指定栏目」必须在选择器内').toBeGreaterThan(pickerSelectAt)
    expect(loopAt, '栏目选项必须由栏目列表渲染').toBeGreaterThan(emptyOptionAt)
  })

  it('② 列表栏目列显示 category_name，未命中回落「—」，不直出 category_id', () => {
    expect(listColumnGuard(SOURCE)).toBe(true)
    const cell = listCategoryCell(SOURCE)
    expect(cell).toContain("|| '—'")
    expect(cell).not.toMatch(/category_id/)
  })

  it('③ 详情栏目显示 category_name，同时仍引用真字段 categoryId（R486:223）', () => {
    expect(detailGuard(SOURCE)).toBe(true)
    expect(detailCategoryLine(SOURCE)).toContain('data-category-id')
  })

  it('④ 提交 body 仍发 categoryId（新建与编辑两处）', () => {
    expect(submitGuard(SOURCE)).toBe(true)
    expect(SOURCE.match(/categoryId: formCategory\.value\.trim\(\)/g)).toHaveLength(2)
  })

  it('⑤ 栏目列表加载失败时降级为手动输入并给出说明，不静默变空', () => {
    expect(fallbackGuard(SOURCE)).toBe(true)
    expect(SOURCE).toContain('columnOptionsFailed')
  })

  it('⑥ 门面 listColumnOptions 命中栏目列表读端，且 listColumns 行为未变', async () => {
    const svc = (await import('../../../../packages/apis/src/domainFacades')).contentCenterService
    expect(typeof svc.listColumns).toBe('function')
    await svc.listColumns()
    await svc.listColumnOptions()
    expect(H.calls).toEqual([
      { verb: 'get', path: '/cms/core/entity/column/list' },
      { verb: 'get', path: '/cms/core/entity/column/list' },
    ])
  })

  it('⑦ 反证：列表直出 UUID 时守卫失守', () => {
    const mutated = SOURCE.replace(listCategoryCell(SOURCE), "<td>{{ String(d.category_id ?? d.categoryId ?? '—') }}</td>")
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(listColumnGuard(mutated)).toBe(false)
  })

  it('⑧ 反证：下拉缺「不指定」项时守卫失守', () => {
    const mutated = SOURCE.replace('<option value="">不指定栏目</option>\n', '')
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(pickerGuard(mutated)).toBe(false)
  })

  it('⑨ 反证：提交丢失 categoryId 时守卫失守', () => {
    const mutated = SOURCE.replace('categoryId: formCategory.value.trim(),', 'categoryId: undefined,')
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(submitGuard(mutated)).toBe(false)
  })

  it('⑩ 反证：详情直出 UUID 或删除降级说明时守卫失守', () => {
    const detailMutated = SOURCE.replace(detailCategoryLine(SOURCE), "<dt>栏目</dt><dd>{{ String(documentDetail.categoryId ?? '') || '—' }}</dd>")
    expect(detailMutated).not.toBe(SOURCE)
    expect(detailGuard(detailMutated)).toBe(false)
    const fallbackMutated = SOURCE.replace('<input id="doc-category" v-model="formCategory" class="o2-input" aria-label="栏目 ID" placeholder="请输入栏目 ID" />', '')
    expect(fallbackMutated).not.toBe(SOURCE)
    expect(fallbackGuard(fallbackMutated)).toBe(false)
  })
})
