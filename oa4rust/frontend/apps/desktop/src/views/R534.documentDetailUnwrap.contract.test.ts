// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R534：文档详情抽屉必须解包 ActionResult 信封后再渲染。
 * 正向：queryFn 含解包表达式且保留 requireSuccess；栏目显示 category_name；空值仍回「—」；
 *       挂载后抽屉渲染真实标题/栏目名/提交人/分钟级时间/状态，不再全「—」。
 * 反证：去掉解包、栏目改回 category_id、删空值占位三种变异必须让守卫失守。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  documents: [] as Array<Record<string, any>>,
  detailCalls: 0,
}))
const Q = vi.hoisted(() => ({ running: 0 }))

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
      get: (path: string) => {
        if (path.startsWith('/document/list/mine')) {
          return Promise.resolve({ type: 'success', data: [...H.documents], message: '', count: H.documents.length, size: 20, position: 0 })
        }
        if (path === '/cms/core/entity/column/list') return Promise.resolve(ok([]))
        const m = /^\/document\/([^/]+)$/.exec(path)
        if (m) {
          H.detailCalls++
          const doc = H.documents.find((d) => d.id === decodeURIComponent(m[1]!))
          return Promise.resolve(doc ? { type: 'success', data: doc, message: '', count: 0, size: 0, position: 0 } : { type: 'error', message: 'document not found' })
        }
        return Promise.resolve(ok({}))
      },
      post: () => Promise.resolve(ok({})),
      put: () => Promise.resolve(ok({})),
      delete: () => Promise.resolve(ok({})),
      upload: () => Promise.resolve(ok({})),
    },
  }
})

vi.mock('@tanstack/vue-query', async () => {
  const { ref, watch } = await import('vue')
  return {
    useQuery: (opts: any) => {
      const data = ref(null as any)
      const error = ref(null as any)
      const isLoading = ref(false)
      const isError = ref(false)
      async function run(): Promise<void> {
        if (opts.enabled && !opts.enabled.value) return
        Q.running++
        isLoading.value = true
        isError.value = false
        try { data.value = await opts.queryFn() } catch (e) { error.value = e; isError.value = true } finally { isLoading.value = false; Q.running-- }
      }
      // 真实 vue-query 在 enabled 变真时才拉详情；简化 mock 用 watch 复刻这一行为。
      if (opts.enabled) watch(opts.enabled, (v: boolean) => { if (v) void run() }, { immediate: true })
      else void run()
      return { data, error, isLoading, isError, refetch: run }
    },
    useQueryClient: () => ({ invalidateQueries: async () => {} }),
  }
})

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentDocumentsView.vue')
const SOURCE = readFileSync(VIEW, 'utf8')

function lineWith(src: string, needle: string): string {
  return src.split('\n').find((line) => line.includes(needle)) ?? ''
}
function detailQueryBlock(src: string): string {
  const start = src.indexOf('const detailQuery = useQuery({')
  if (start < 0) return ''
  const end = src.indexOf('\n})', start)
  return src.slice(start, end)
}
function unwrapGuard(src: string): boolean {
  const block = detailQueryBlock(src)
  return block.includes('requireSuccess(') && /response\?\.data\?\.data \?\? response\?\.data \?\? \{\}/.test(block)
}
function detailCategoryGuard(src: string): boolean {
  const line = lineWith(src, '<dt>栏目</dt>')
  return /String\(documentDetail\.categoryName/.test(line) && !/\{\{\s*String\(documentDetail\.categoryId/.test(line)
}
function placeholderGuard(src: string): boolean {
  return ['<dt>标题</dt>', '<dt>栏目</dt>', '<dt>提交人</dt>', '<dt>创建时间</dt>'].every((needle) => lineWith(src, needle).includes("'—'"))
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./ContentDocumentsView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.mount(host)
  return { host, app }
}
async function waitFor(cond: () => boolean, label: string): Promise<void> {
  for (let i = 0; i < 400; i++) {
    await Promise.resolve()
    await nextTick()
    if (cond()) return
  }
  throw new Error('等待超时：' + label)
}

beforeEach(() => {
  H.detailCalls = 0
  Q.running = 0
  H.documents = [{
    id: 'c289d117-e1c3-4bba-be83-d720fac9a8cd',
    title: 'E2E栏目验收-841165-EDIT',
    category_id: '7507f978-0000-4000-8000-000000000001',
    category_name: 'R346V21138232-CmsColumn-EDIT',
    creator: 'admin',
    status: 'draft',
    create_time: '2026-12-10 18:03:06.569997',
    content: '正文写入验证-1796',
  }]
})

describe('R534 文档详情抽屉信封解包', () => {
  it('① detailQuery 含解包表达式且保留 requireSuccess 错误拦截', () => {
    expect(unwrapGuard(SOURCE), '详情 queryFn 必须解包信封').toBe(true)
    expect(detailQueryBlock(SOURCE)).toContain('requireSuccess(await contentCenterService.getDocumentDetail(selectedId.value))')
  })

  it('② 详情栏目渲染点使用 categoryName，不插值 categoryId', () => {
    expect(detailCategoryGuard(SOURCE)).toBe(true)
    expect(lineWith(SOURCE, '<dt>栏目</dt>')).toContain(':data-category-id')
  })

  it('③ 标题/栏目/提交人/创建时间空值仍回「—」', () => {
    expect(placeholderGuard(SOURCE)).toBe(true)
  })

  it('④ 创建时间走 formatBusinessDateTime（分钟级），状态用 StatusTag', () => {
    expect(lineWith(SOURCE, '<dt>创建时间</dt>')).toContain('formatBusinessDateTime')
    const statusLine = lineWith(SOURCE, '<dt>状态</dt>')
    expect(statusLine).toContain('<StatusTag')
    expect(statusLine).toContain(':label-map="STATUS_LABELS"')
  })

  it('⑤ 列表 query 未被本次修复改动（仍走门面 + 服务端参数）', () => {
    expect(SOURCE).toContain('contentCenterService.listMyDocuments({')
    expect(SOURCE).toContain('keyword: appliedKeyword.value || undefined')
    expect(SOURCE).toContain(':total="total"')
  })

  it('⑥ 挂载后点开文档行：抽屉渲染真实字段，不再全「—」，栏目不直出 UUID', async () => {
    const { host, app } = await mountView()
    await waitFor(() => !!host.querySelector('[data-testid="content-document-row"]'), '列表行')
    host.querySelector<HTMLElement>('[data-testid="content-document-row"]')!.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await waitFor(() => H.detailCalls > 0 && Q.running === 0 && !!host.querySelector('[data-testid="content-document-detail"] dl'), '详情加载完成')
    const drawer = host.querySelector('[data-testid="content-document-detail"]')!
    const text = drawer.textContent ?? ''
    expect(text).toContain('E2E栏目验收-841165-EDIT')
    expect(text).toContain('R346V21138232-CmsColumn-EDIT')
    expect(text).toContain('admin')
    expect(text).toContain('2026-12-10 18:03')
    expect(text, '时间必须截到分钟').not.toContain('18:03:06')
    expect(text).toContain('草稿')
    expect(text, '栏目不得直出 UUID').not.toContain('7507f978')
    expect(drawer.querySelector('[data-category-id]')?.getAttribute('data-category-id')).toBe('7507f978-0000-4000-8000-000000000001')
    app.unmount()
    host.remove()
  })

  it('⑦ 反证：去掉信封解包后守卫失守', () => {
    const mutated = SOURCE.replace(
      '    return (response?.data?.data ?? response?.data ?? {}) as Record<string, unknown>',
      '    return response as Record<string, unknown>',
    )
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(unwrapGuard(mutated)).toBe(false)
  })

  it('⑧ 反证：栏目改回 category_id 后守卫失守', () => {
    const mutated = SOURCE.replace(
      lineWith(SOURCE, '<dt>栏目</dt>'),
      "<dt>栏目</dt><dd :data-category-id=\"String(documentDetail.categoryId ?? '')\">{{ String(documentDetail.categoryId ?? '') || '—' }}</dd>",
    )
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(detailCategoryGuard(mutated)).toBe(false)
  })

  it('⑨ 反证：删掉空值占位后守卫失守', () => {
    const mutated = SOURCE.replace(
      '<dt>标题</dt><dd>{{ String(documentDetail.title ?? \'—\') }}</dd>',
      "<dt>标题</dt><dd>{{ String(documentDetail.title ?? '') }}</dd>",
    )
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(placeholderGuard(mutated)).toBe(false)
  })
})
