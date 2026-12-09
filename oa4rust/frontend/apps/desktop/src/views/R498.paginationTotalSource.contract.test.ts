// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * t52 服务端分页总数口径：待办/抄送两页的总数只能取信封 count（后端信封无 total），
 * 不能只读 total，也不能把当前页行数当总数。「共 N 条」与 Pagination total 必须同源。
 * 运行时断言真实挂载视图后读分页区文本；反证用例证明旧口径在同一信封下取不到 25。
 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { describe, expect, it, vi } from 'vitest'
import { createApp, h, nextTick, ref } from 'vue'

vi.mock('@tanstack/vue-query', () => ({
  useQuery: (opts: any) => {
    const data = ref(null)
    const error = ref<unknown>(null)
    const isLoading = ref(true)
    Promise.resolve().then(async () => {
      try { data.value = await opts.queryFn() } catch (err) { error.value = err } finally { isLoading.value = false }
    })
    return { data, error, isLoading, refetch: () => {} }
  },
  useQueryClient: () => ({ invalidateQueries: () => {} }),
}))

const ROWS = [{ id: 'a', title: '甲' }, { id: 'b', title: '乙' }, { id: 'c', title: '丙' }]
/** 真机信封形状：keys=[data,type,message,date,spent,size,count,position]，没有 total。 */
const ENVELOPE = { data: { data: ROWS, type: 'success', message: '', date: '', spent: 0, size: 3, count: 25, position: 0 } }
vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve(ENVELOPE),
    post: () => Promise.resolve(ENVELOPE),
    put: () => Promise.resolve(ENVELOPE),
    delete: () => Promise.resolve(ENVELOPE),
  },
  useSession: () => ({ state: { user: null } }),
}))

const VDIR = import.meta.dirname
const TODO_VIEW = resolve(VDIR, 'WorkbenchTodo.vue')
const CC_VIEW = resolve(VDIR, 'ApprovalCcView.vue')
const src = (path: string) => readFileSync(path, 'utf8')

async function mount(View: unknown) {
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(View as any)
  app.component('router-link', { props: ['to'], setup(props: any, { slots }: any) { return () => h('a', { href: props.to }, slots.default?.()) } })
  app.mount(host)
  for (let i = 0; i < 40; i++) { await Promise.resolve(); await nextTick() }
  return { host, app }
}
const info = (host: HTMLElement) => host.querySelector('.o2-pagination__info')?.textContent?.trim() ?? ''

describe('t52 服务端分页总数：取信封 count，不取 total、不取当前页行数', () => {
  it('①两视图都优先取 count，且「共 N 条」与 Pagination total 同源', () => {
    const todo = src(TODO_VIEW)
    const cc = src(CC_VIEW)
    for (const [label, source] of [['WorkbenchTodo', todo], ['ApprovalCcView', cc]] as const) {
      expect(source, label + ' 未读信封 count').toContain('response?.data?.count')
      expect(source, label + ' 仍只读 total').not.toContain('const rawTotal = response?.data?.total ?? response?.total')
    }
    expect(cc, '抄送页仍把当前页行数当总数').not.toContain(':total="rows.length"')
    expect(cc, '「共 N 条」与 Pagination 未同源').toContain('共 {{ totalCount }} 条')
    expect(cc).toContain(':total="totalCount"')
    expect(todo).toContain(':total="totalCount"')
  })

  it('②抄送页：rows.length=3 而 count=25 时取 count（第 1 / 2 页）', async () => {
    const { host, app } = await mount((await import('./ApprovalCcView.vue')).default)
    const text = info(host)
    expect(text, '未取 count').toContain('共 25 条')
    expect(text, '总页数仍按行数算').toContain('第 1 / 2 页')
    expect(text).not.toContain('共 3 条')
    app.unmount(); host.remove()
  })

  it('③待办页：同信封下不再显示「共 0 条」', async () => {
    const { host, app } = await mount((await import('./WorkbenchTodo.vue')).default)
    const text = info(host)
    expect(text, '总数仍恒 0').not.toContain('共 0 条')
    expect(text).toContain('共 25 条')
    expect(text).toContain('第 1 / 2 页')
    app.unmount(); host.remove()
  })

  it('④反证：同一信封下旧口径分别得 0 与 3，都不等于 25，故②③必红', () => {
    const envelope: any = ENVELOPE.data
    const legacyOnlyTotal = envelope?.total ?? 0
    const legacyRowsLength = envelope.data.length
    expect(legacyOnlyTotal, '旧待办口径').toBe(0)
    expect(legacyRowsLength, '旧抄送口径').toBe(3)
    expect([legacyOnlyTotal, legacyRowsLength]).not.toContain(25)
  })
})
