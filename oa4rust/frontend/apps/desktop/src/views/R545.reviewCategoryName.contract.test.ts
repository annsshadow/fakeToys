// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * R545：内容审核页「栏目」列必须优先显示后端蛇形 category_name，而不是裸 UUID。
 * 正向：表达式以 row.category_name 为首选且保留 R15 逐字要求的旧回退链与 category_id 引用；
 *       挂载后：有栏目名显示名、空串/纯空白回落「—」、无蛇形键时仍走驼峰回退。
 * 反证：去掉 category_name、空值兜底改 || ''、无条件显示 category_id 三种变异必须让守卫失守。
 */
// @vitest-environment jsdom
import { createApp, h, nextTick } from 'vue'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { beforeEach, describe, expect, it, vi } from 'vitest'

const H = vi.hoisted(() => ({ rows: [] as Array<Record<string, any>> }))

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ data: {} }),
    post: (path: string) => {
      if (path.startsWith('/document/filter/list')) {
        return Promise.resolve({ data: [...H.rows], type: 'success', message: '', count: H.rows.length, size: 50, position: 0 })
      }
      return Promise.resolve({ data: {}, type: 'success', message: '', count: 0, size: 0, position: 0 })
    },
    put: () => Promise.resolve({ data: { type: 'success' } }),
    delete: () => Promise.resolve({ data: {} }),
  },
}))

vi.mock('@tanstack/vue-query', async () => {
  const { ref } = await import('vue')
  return {
    useQuery: (opts: any) => {
      const data = ref(null as unknown)
      const error = ref(null as unknown)
      const isLoading = ref(false)
      const isError = ref(false)
      Promise.resolve(opts.queryFn()).then((v: unknown) => { data.value = v }).catch((e: unknown) => { error.value = e; isError.value = true })
      return { data, error, isLoading, isError, refetch: () => {} }
    },
    useQueryClient: () => ({ invalidateQueries: () => {} }),
  }
})

const VDIR = import.meta.dirname
const VIEW = resolve(VDIR, 'ContentReviewView.vue')
const SOURCE = readFileSync(VIEW, 'utf8')

function categoryLine(src: string): string {
  return src.split('\n').find((line) => line.includes('row.category_name')) ?? ''
}
function categoryGuard(src: string): boolean {
  const line = categoryLine(src)
  return line.includes('row.category_name ?? row.categoryName ?? row.category_title ?? row.category_id')
    && line.includes(".trim() || '—'")
}
function emptyFallbackGuard(src: string): boolean {
  return categoryLine(src).includes(".trim() || '—'")
}

async function mountView(): Promise<{ host: HTMLElement; app: ReturnType<typeof createApp> }> {
  const { default: View } = await import('./ContentReviewView.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 120; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}

function categoryCell(host: HTMLElement): string {
  const row = host.querySelector('[data-testid="content-review-row"]')
  return row ? (row.querySelectorAll('td')[1]?.textContent ?? '') : ''
}

beforeEach(() => { H.rows = [] })

describe('R545 审核页栏目列优先 category_name', () => {
  it('① 源码表达式以 row.category_name 为首选，且 R15 逐字要求的旧回退链与 category_id 引用仍在', () => {
    const line = categoryLine(SOURCE)
    expect(line, '必须前置插入 category_name').toContain('row.category_name ?? row.categoryName ?? row.category_title ?? row.category_id')
    expect(line, 'R15:40/93 要求 row.category_id 引用').toMatch(/row\.category_id/)
    expect(line, 'R15:222 要求整串回退链').toMatch(/row\.categoryName \?\? row\.category_title \?\? row\.category_id/)
    expect(line, '空值必须回落破折号').toContain(".trim() || '—'")
  })

  it('② 挂载：有 category_name 时显示栏目名，不显示 UUID', async () => {
    H.rows = [{ id: 'r-1', title: '待审稿', status: 'draft', category_name: 'R346栏目', category_id: '7507f978-7204-4771-9365-f1fedd7e0809' }]
    const { host, app } = await mountView()
    expect(categoryCell(host)).toBe('R346栏目')
    expect(host.textContent ?? '', '不得直出 UUID').not.toContain('7507f978')
    app.unmount(); host.remove()
  })

  it('③ 挂载：category_name 为空串时回落「—」，不显示空单元格', async () => {
    H.rows = [{ id: 'r-2', title: '待审稿', status: 'draft', category_name: '', category_id: '7507f978-7204-4771-9365-f1fedd7e0809' }]
    const { host, app } = await mountView()
    expect(categoryCell(host)).toBe('—')
    app.unmount(); host.remove()
  })

  it('④ 挂载：category_name 为纯空白时回落「—」', async () => {
    H.rows = [{ id: 'r-3', title: '待审稿', status: 'draft', category_name: '   ' }]
    const { host, app } = await mountView()
    expect(categoryCell(host)).toBe('—')
    app.unmount(); host.remove()
  })

  it('⑤ 挂载：无蛇形键时保留驼峰回退链', async () => {
    H.rows = [{ id: 'r-4', title: '待审稿', status: 'draft', categoryName: '驼峰栏目' }]
    const { host, app } = await mountView()
    expect(categoryCell(host)).toBe('驼峰栏目')
    app.unmount(); host.remove()
  })

  it('⑥ 反证 a：去掉 category_name 后守卫失守', () => {
    const mutated = SOURCE.replace(categoryLine(SOURCE), categoryLine(SOURCE).replace('row.category_name ?? ', ''))
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(categoryGuard(mutated)).toBe(false)
  })

  it('⑦ 反证 b：空值兜底改成 || 空串后守卫失守', () => {
    const mutated = SOURCE.replace(categoryLine(SOURCE), categoryLine(SOURCE).replace(".trim() || '—'", ".trim() || ''"))
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(emptyFallbackGuard(mutated)).toBe(false)
  })

  it('⑧ 反证 c：无条件显示 category_id 后守卫失守', () => {
    const mutated = SOURCE.replace(categoryLine(SOURCE), `<td>{{ String(row.category_id ?? '') }}</td>`)
    expect(mutated, '变异必须真实发生').not.toBe(SOURCE)
    expect(categoryGuard(mutated)).toBe(false)
  })
})
