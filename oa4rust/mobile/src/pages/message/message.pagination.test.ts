// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t46 · 消息中心分页：此前只拉最近 20 条，更早的消息不可达。
 *
 * 抽取真实 mergeMessageRows/loadMore 片段，在 vm 里用门面桩驱动：
 * 追加去重、短页即到底、并发只发一次、失败保留已有行。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'message.vue'), 'utf8')
const PAGE_SIZE = Number(/const PAGE_SIZE = (\d+)/.exec(source)?.[1] ?? 20)

let code = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('function mergeMessageRows')
  expect(start, 'message.vue 必须有 mergeMessageRows').toBeGreaterThan(-1)
  const end = body.indexOf('async function markRead', start)
  expect(end, 'loadMore 之后必须有 markRead 边界').toBeGreaterThan(start)
  const js = (
    await transformWithEsbuild(body.slice(start, end), 't46-message.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  code = `${js}\nmodule.exports = { loadMore, mergeMessageRows }`
})

interface Harness {
  loadMore: () => Promise<void>
  merge: (existing: Array<{ id: string }>, incoming: Array<{ id: string }>) => Array<{ id: string }>
  rows: { value: Array<{ id: string }> }
  hasMore: { value: boolean }
  page: { value: number }
  loadingMore: { value: boolean }
  loadError: { value: string }
  requests: Array<{ count: number; page: number }>
  release: () => void
}

function run(opts: { rows?: Array<{ id: string }>; page?: number; hasMore?: boolean; fail?: boolean; gate?: boolean } = {}): Harness {
  const requests: Array<{ count: number; page: number }> = []
  let release!: () => void
  const gate = new Promise<void>((resolve) => {
    release = resolve
  })
  const h = {
    rows: { value: opts.rows ?? Array.from({ length: PAGE_SIZE }, (_, i) => ({ id: 'm' + i })) },
    hasMore: { value: opts.hasMore ?? true },
    page: { value: opts.page ?? 1 },
    loadingMore: { value: false },
    loading: { value: false },
    loadError: { value: '' },
  }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    Error,
    Promise,
    PAGE_SIZE,
    moreSeq: 0,
    describeLoadError: (label: string, e: unknown) => label + '：' + (e instanceof Error ? e.message : String(e)),
    idOf: (row: { id?: unknown }) => (typeof row?.id === 'string' ? row.id : ''),
    ...h,
    messageApi: {
      listMine: async (count: number, page: number) => {
        requests.push({ count, page })
        if (opts.gate) await gate
        if (opts.fail) throw new Error('boom')
        // 第 2 页满页、第 3 页短页：验证 hasMore 的计算。
        const size = page >= 3 ? 3 : PAGE_SIZE
        return { data: Array.from({ length: size }, (_, i) => ({ id: 'p' + page + '-' + i })) }
      },
    },
  }
  vm.createContext(sandbox)
  new vm.Script(code).runInContext(sandbox)
  return { loadMore: sandbox.module.exports.loadMore, merge: sandbox.module.exports.mergeMessageRows, requests, release, ...h }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('消息中心分页（t46）', () => {
  it('第 2 页追加到列表，满页时仍可继续', async () => {
    const h = run()
    await h.loadMore()
    expect(h.requests).toEqual([{ count: PAGE_SIZE, page: 2 }])
    expect(h.rows.value.length).toBe(PAGE_SIZE * 2)
    expect(h.page.value).toBe(2)
    expect(h.hasMore.value).toBe(true)
  })

  it('短页即到底，不再发请求', async () => {
    const h = run({ page: 2 })
    await h.loadMore()
    expect(h.requests.length).toBe(1)
    expect(h.hasMore.value, '第 3 页只有 3 条 → 到底').toBe(false)
    await h.loadMore()
    expect(h.requests.length).toBe(1)
  })

  it('并发触发只发一次', async () => {
    const h = run({ gate: true })
    const first = h.loadMore()
    const second = h.loadMore()
    await flush()
    expect(h.requests.length).toBe(1)
    h.release()
    await Promise.all([first, second])
  })

  it('失败保留已加载行、给出错误并释放加载态', async () => {
    const h = run({ fail: true })
    await h.loadMore()
    expect(h.rows.value.length).toBe(PAGE_SIZE)
    expect(h.hasMore.value).toBe(true)
    expect(h.loadingMore.value, '失败后必须释放加载态').toBe(false)
    expect(h.loadError.value).toContain('加载更多消息失败')
  })

  it('按消息 id 去重合并，空 id 不入列表', () => {
    const h = run()
    expect(h.merge([{ id: 'a' }, { id: 'b' }], [{ id: 'b' }, { id: 'c' }, { id: '' }])).toEqual([
      { id: 'a' },
      { id: 'b' },
      { id: 'c' },
    ])
  })
})
