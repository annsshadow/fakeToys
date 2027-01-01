// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/** #641 移动审核全量分页加载；#652 旧审核响应不关闭新详情；#654 栏目与创建时间真字段。 */
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'

const src = readFileSync(resolve(import.meta.dirname, 'review.vue'), 'utf8')
const setup = src.slice(src.indexOf('<script setup lang="ts">'), src.indexOf('</script>'))

let compiled = ''
beforeEach(async () => {
  const loadStart = setup.indexOf('async function load()')
  const loadEnd = setup.indexOf('onShow(', loadStart)
  const actStart = setup.indexOf('async function approve(')
  const actEnd = setup.indexOf('</script>', actStart)
  const code = setup.slice(loadStart, loadEnd) + '\n' + setup.slice(actStart, actEnd)
  const js = (await transformWithEsbuild(code, 'mobile-review.ts', { loader: 'ts', format: 'cjs', target: 'es2022' })).code
  compiled = js + '\nmodule.exports = { load, approve, reject }'
})

function run(opts: { listForReview?: (params: any) => Promise<any>; approve?: () => Promise<any>; reject?: () => Promise<any> } = {}) {
  const params: any[] = []
  const calls = { approve: 0, reject: 0 }
  const toasts: string[] = []
  const modals: Array<(ok: boolean) => void> = []
  const h = {
    rows: { value: [] as any[] },
    serverTotal: { value: null as number | null },
    selected: { value: null as any },
    statusFilter: { value: 'all' } as { value: string },
    keyword: { value: '' },
    rejectReason: { value: '' as string },
    loading: { value: false },
    error: { value: '' },
    actionError: { value: '' },
    busy: { value: false },
    detailToken: { value: 0 },
    pageSize: { value: 50 },
    params, calls, toasts, modals,
  }
  const sandbox: Record<string, any> = {
    exports: {}, module: { exports: {} }, Error, Promise, Number, String, Array,
    ...h,
    reviewMatches: (status: string, filter: string) => filter === 'all' ? true : status === filter,
    countOf: (key: string) => key === 'all' ? (h.serverTotal.value ?? h.rows.value.length) : h.rows.value.filter((r: any) => String(r.status ?? '').toLowerCase() === key).length,
    idOf: (row: any) => String(row.id ?? ''),
    titleOf: (row: any) => String(row.title ?? ''),
    closeDetail: () => { h.detailToken.value += 1; h.selected.value = null; h.rejectReason.value = '' },
    load: () => Promise.resolve(),
    uni: {
      showModal: (o: any) => { modals.push((ok: boolean) => o.success?.({ confirm: ok })) },
      showToast: (o: any) => toasts.push(String(o.title ?? '')),
    },
    contentCenter: {
      listForReview: (p: any) => { params.push(p); return opts.listForReview ? opts.listForReview(p) : Promise.resolve({ data: [], count: 0 }) },
      approve: () => { calls.approve += 1; return opts.approve ? opts.approve() : Promise.resolve({}) },
      reject: () => { calls.reject += 1; return opts.reject ? opts.reject() : Promise.resolve({}) },
    },
  }
  vm.createContext(sandbox)
  new vm.Script(compiled).runInContext(sandbox)
  sandbox.load = sandbox.module.exports.load
  return { ...h, ...sandbox.module.exports }
}

describe('移动内容审核 #641/#652/#654', () => {
  it('#641 按服务端 count 续页拉全量，末页待审文档可见且全量计数正确', async () => {
    const h = run({
      listForReview: async (p: any) => p.page === 1
        ? { data: Array.from({ length: 50 }, (_, i) => ({ id: 'd-' + (i + 1), status: 'published' })), count: 51 }
        : { data: [{ id: 'd-51', title: '最早待审', status: 'draft' }], count: 51 },
    })
    await h.load()
    expect(h.params).toEqual([{ page: 1, size: 50 }, { page: 2, size: 50 }])
    expect(h.rows.value.length).toBe(51)
    expect(h.serverTotal.value).toBe(51)
    expect(h.rows.value.some((r: any) => r.id === 'd-51')).toBe(true)
  })

  it('#652 A 的成功延迟返回时已切到 B：B 详情与退回意见不受影响', async () => {
    let release!: (v: unknown) => void
    const gate = new Promise((r) => { release = r })
    const h = run({ approve: () => gate })
    const rowA = { id: 'doc-A', title: 'A' }
    const rowB = { id: 'doc-B', title: 'B' }
    h.selected.value = rowA
    const first = h.approve(rowA)
    await Promise.resolve()
    h.modals[0](true)
    await Promise.resolve()
    // 切到 B 并填写新意见。
    h.detailToken.value += 1
    h.selected.value = rowB
    h.rejectReason.value = 'B 意见'
    release({})
    await first
    expect(h.selected.value, 'A 的成功不得关闭 B 详情').toEqual(rowB)
    expect(h.rejectReason.value, 'A 的成功不得清空 B 草稿').toBe('B 意见')
    expect(h.actionError.value).toBe('')
  })

  it('#652 A 失败延迟返回时错误不写到 B 详情下', async () => {
    let fail!: (e: unknown) => void
    const gate = new Promise((_r, rej) => { fail = rej })
    const h = run({ reject: () => gate })
    const rowA = { id: 'doc-A', title: 'A' }
    const rowB = { id: 'doc-B', title: 'B' }
    h.selected.value = rowA
    h.rejectReason.value = 'A 退回'
    const first = h.reject(rowA)
    await Promise.resolve()
    h.modals[0](true)
    await Promise.resolve()
    h.detailToken.value += 1
    h.selected.value = rowB
    fail(new Error('A 的写失败'))
    await first
    expect(h.actionError.value, '旧请求错误不得串到 B').toBe('')
    expect(h.selected.value).toEqual(rowB)
  })

  it('#654 详情展示 category_name 与创建时间而非更新时间占位', () => {
    expect(src).toContain('selected.category_name ?? selected.categoryName')
    expect(src).toContain('>创建时间<')
    expect(src).toContain('selected.create_time ?? selected.createTime')
    expect(src).not.toContain(">更新时间</text><text class=\"v\">{{ formatDateTime(String(selected.updateTime ?? selected.createTime ?? '')))")
  })
})
