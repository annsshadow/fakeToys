// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R539：文档标题为空串/纯空白时三处渲染点统一回落「未命名文档」。
 * 正向：三视图源码兜底表达式命中；挂载文档列表与审核列表：空串/纯空白 → 「未命名文档」，
 *       正常标题原样显示（不去首尾空白），同行其它列仍「—」；抽屉标题行保持 '—'。
 * 反证：去掉某视图兜底、把「未命名文档」换成「—」、非空标题也被无条件覆盖 三种变异必须让守卫失守。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({
  documents: [] as Array<Record<string, any>>,
  reviews: [] as Array<Record<string, any>>,
}))

vi.mock('@oa4rust/sdk', () => {
  const ok = (data: unknown) => ({ type: 'success', data, message: '', count: 0, size: 0, position: 0 })
  return {
    ApiError: class ApiError extends Error {},
    extractErrorMessage: (response: any) => String(response?.message ?? response?.prompt ?? ''),
    useSession: () => ({ state: { user: null } }),
    api: {
      get: (path: string) => {
        if (path.startsWith('/document/list/mine')) {
          return Promise.resolve({ type: 'success', data: [...H.documents], message: '', count: H.documents.length, size: 20, position: 0 })
        }
        if (path === '/cms/core/entity/column/list') return Promise.resolve(ok([]))
        return Promise.resolve(ok({}))
      },
      post: (path: string) => {
        if (path.startsWith('/document/filter/list')) {
          return Promise.resolve({ type: 'success', data: [...H.reviews], message: '', count: H.reviews.length, size: 50, position: 0 })
        }
        return Promise.resolve(ok({}))
      },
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
        isLoading.value = true
        isError.value = false
        try { data.value = await opts.queryFn() } catch (e) { error.value = e; isError.value = true } finally { isLoading.value = false }
      }
      if (opts.enabled) watch(opts.enabled, (v: boolean) => { if (v) void run() }, { immediate: true })
      else void run()
      return { data, error, isLoading, isError, refetch: run }
    },
    useQueryClient: () => ({ invalidateQueries: async () => {} }),
  }
})

const VDIR = import.meta.dirname
const DOCS_VIEW = resolve(VDIR, 'ContentDocumentsView.vue')
const REVIEW_VIEW = resolve(VDIR, 'ContentReviewView.vue')
const DETAIL_VIEW = resolve(VDIR, 'ContentDetailView.vue')
const DOCS_SOURCE = readFileSync(DOCS_VIEW, 'utf8')
const REVIEW_SOURCE = readFileSync(REVIEW_VIEW, 'utf8')
const DETAIL_SOURCE = readFileSync(DETAIL_VIEW, 'utf8')

function lineWith(src: string, needle: string): string {
  return src.split('\n').find((line) => line.includes(needle)) ?? ''
}
const occurrences = (text: string, needle: string): number => text.split(needle).length - 1

function docsTitleGuard(src: string): boolean {
  const line = lineWith(src, 'class="o2-cell-strong"')
  return line.includes("String(d.title ?? '').trim()") && line.includes("'未命名文档'") && line.includes('String(d.title)')
}
function reviewTitleGuard(src: string): boolean {
  const line = lineWith(src, 'class="o2-cell-strong"')
  return line.includes("String(row.title ?? row.name ?? '').trim()") && line.includes("'未命名文档'") && occurrences(line, "String(row.title ?? row.name ?? '')") >= 2
}
function detailTitleGuard(src: string): boolean {
  const line = lineWith(src, '<dt>标题</dt>')
  return line.includes("String(detail.title ?? detail.name ?? '').trim()") && line.includes("'未命名文档'") && occurrences(line, "String(detail.title ?? detail.name ?? '')") >= 2
}

async function waitFor(cond: () => boolean, label: string): Promise<void> {
  for (let i = 0; i < 400; i++) {
    await Promise.resolve()
    await nextTick()
    if (cond()) return
  }
  throw new Error('等待超时：' + label)
}

async function mountView(component: any): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(component)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  return { host, app }
}

function cellsOf(host: HTMLElement, selector: string): string[] {
  const row = host.querySelector(selector)
  return row ? Array.from(row.querySelectorAll('td')).map((td) => td.textContent ?? '') : []
}

beforeEach(() => { H.documents = []; H.reviews = [] })

describe('R539 标题空值统一回落「未命名文档」', () => {
  it('① 三视图源码兜底命中：trim 判空 + 未命名文档 + 非空走原值；其它字段仍「—」占位', () => {
    expect(docsTitleGuard(DOCS_SOURCE), '文档列表标题兜底缺失').toBe(true)
    expect(reviewTitleGuard(REVIEW_SOURCE), '审核列表标题兜底缺失').toBe(true)
    expect(detailTitleGuard(DETAIL_SOURCE), '详情标题兜底缺失').toBe(true)
    expect(lineWith(DOCS_SOURCE, '<dt>标题</dt>'), '抽屉标题行不得改动（R534 锁破折号）').toContain("String(documentDetail.title ?? '—')")
    for (const needle of ['<dt>栏目</dt>', '<dt>更新人</dt>', '<dt>更新时间</dt>']) {
      expect(lineWith(DETAIL_SOURCE, needle), needle + ' 不得被改成「未命名」').not.toContain('未命名')
    }
  })

  it('② 文档列表：空串标题 → 未命名文档，同行栏目/提交人仍「—」', async () => {
    H.documents = [{ id: 'doc-empty', title: '', status: 'draft' }]
    const { default: View } = await import('./ContentDocumentsView.vue')
    const { host, app } = await mountView(View)
    await waitFor(() => !!host.querySelector('[data-testid="content-document-row"]'), '文档行')
    const cells = cellsOf(host, '[data-testid="content-document-row"]')
    expect(cells[0]).toBe('未命名文档')
    expect(cells[1]).toBe('—')
    expect(cells[2]).toBe('—')
    expect(cells.filter((t) => t.includes('未命名文档'))).toHaveLength(1)
    app.unmount(); host.remove()
  })

  it('③ 文档列表：纯空白标题 → 未命名文档', async () => {
    H.documents = [{ id: 'doc-space', title: '   ', status: 'draft' }]
    const { default: View } = await import('./ContentDocumentsView.vue')
    const { host, app } = await mountView(View)
    await waitFor(() => !!host.querySelector('[data-testid="content-document-row"]'), '文档行')
    expect(cellsOf(host, '[data-testid="content-document-row"]')[0]).toBe('未命名文档')
    app.unmount(); host.remove()
  })

  it('④ 文档列表：正常标题原样显示（不去首尾空白）', async () => {
    H.documents = [{ id: 'doc-normal', title: ' 正常标题 ', status: 'draft' }]
    const { default: View } = await import('./ContentDocumentsView.vue')
    const { host, app } = await mountView(View)
    await waitFor(() => !!host.querySelector('[data-testid="content-document-row"]'), '文档行')
    expect(cellsOf(host, '[data-testid="content-document-row"]')[0]).toBe(' 正常标题 ')
    app.unmount(); host.remove()
  })

  it('⑤ 审核列表：空串标题 → 未命名文档，同行栏目/提交人仍「—」', async () => {
    H.reviews = [{ id: 'r-empty', title: '', status: 'draft' }]
    const { default: View } = await import('./ContentReviewView.vue')
    const { host, app } = await mountView(View)
    await waitFor(() => !!host.querySelector('[data-testid="content-review-row"]'), '审核行')
    const cells = cellsOf(host, '[data-testid="content-review-row"]')
    expect(cells[0]).toBe('未命名文档')
    expect(cells[1]).toBe('—')
    expect(cells[2]).toBe('—')
    app.unmount(); host.remove()
  })

  it('⑥ 审核列表：纯空白 → 未命名文档；正常标题原样', async () => {
    H.reviews = [{ id: 'r-space', title: '  ', status: 'draft' }, { id: 'r-normal', title: '年度规划稿', status: 'draft' }]
    const { default: View } = await import('./ContentReviewView.vue')
    const { host, app } = await mountView(View)
    await waitFor(() => host.querySelectorAll('[data-testid="content-review-row"]').length === 2, '两条审核行')
    const titles = Array.from(host.querySelectorAll('[data-testid="content-review-row"]')).map((row) => row.querySelector('td')?.textContent)
    expect(titles).toEqual(['未命名文档', '年度规划稿'])
    app.unmount(); host.remove()
  })

  it('⑦ 反证 a：文档列表兜底改回 String(d.title ?? 破折号) 后守卫失守', () => {
    const mutated = DOCS_SOURCE.replace(
      lineWith(DOCS_SOURCE, 'class="o2-cell-strong"'),
      `<td class="o2-cell-strong">{{ String(d.title ?? '—') }}</td>`,
    )
    expect(mutated, '变异必须真实发生').not.toBe(DOCS_SOURCE)
    expect(docsTitleGuard(mutated)).toBe(false)
  })

  it('⑧ 反证 b：把「未命名文档」换成破折号后守卫失守', () => {
    const line = lineWith(REVIEW_SOURCE, 'class="o2-cell-strong"')
    const mutated = REVIEW_SOURCE.replace(line, line.replace("'未命名文档'", "'—'"))
    expect(mutated, '变异必须真实发生').not.toBe(REVIEW_SOURCE)
    expect(reviewTitleGuard(mutated)).toBe(false)
  })

  it('⑨ 反证 c：非空标题也被无条件覆盖后守卫失守', () => {
    const mutated = DETAIL_SOURCE.replace(
      lineWith(DETAIL_SOURCE, '<dt>标题</dt>'),
      `<dt>标题</dt><dd>{{ '未命名文档' }}</dd>`,
    )
    expect(mutated, '变异必须真实发生').not.toBe(DETAIL_SOURCE)
    expect(detailTitleGuard(mutated)).toBe(false)
  })
})
