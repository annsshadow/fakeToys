// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t46/t56/t66 · 消息中心分页与整表重载的交互。
 *
 * 抽取真实 load/invalidateLoadMore/mergeMessageRows/loadMore/retryFailedPage 片段，在 vm 驱动：
 * 追加去重、短页即到底、并发只发一次、失败保留已有行并在底部可重试、
 * 整表 load() 会作废在途页并清掉旧的失败态。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'
import { encodeInboxCursor } from '../../utils/inboxCursor'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'message.vue'), 'utf8')
const PAGE_SIZE = Number(/const PAGE_SIZE = (\d+)/.exec(source)?.[1] ?? 20)

let code = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('async function load(')
  expect(start, 'message.vue 必须有 load').toBeGreaterThan(-1)
  const end = body.indexOf('async function markRead', start)
  expect(end, 'load 之后必须有 markRead 边界').toBeGreaterThan(start)
  const js = (
    await transformWithEsbuild(body.slice(start, end), 't66-message.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  code = `${js}\nmodule.exports = { load, loadMore, mergeMessageRows, invalidateLoadMore, retryFailedPage }`
})

interface Harness {
  load: () => Promise<void>
  loadMore: (targetPage?: number) => Promise<void>
  merge: (existing: Array<{ id: string }>, incoming: Array<{ id: string }>) => Array<{ id: string }>
  invalidateLoadMore: () => void
  retryFailedPage: () => void
  rows: { value: Array<{ id: string }> }
  hasMore: { value: boolean }
  page: { value: number }
  loadingMore: { value: boolean }
  loadError: { value: string }
  loadMoreFailed: { value: boolean }
  failedPage: { value: number }
  requests: Array<{ count: number; page: number }>
  loads: number
  release: () => void
}

function run(opts: { rows?: Array<{ id: string }>; page?: number; hasMore?: boolean; fail?: boolean; failOnce?: boolean; gate?: boolean } = {}): Harness {
  const requests: Array<{ count: number; page: number }> = []
  let failures = 0
  let loads = 0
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
    loaded: { value: false },
    loadError: { value: '' },
    loadMoreFailed: { value: false },
    failedPage: { value: 0 },
    cursor: { value: '' },
    markError: { value: '' },
    expandedRow: { value: null },
    readIds: { value: new Set<string>() },
    unreadTotal: { value: 0 },
    session: { user: { unique: 'u1' } },
  }
  const sandbox: Record<string, any> = {
    exports: {},
    module: { exports: {} },
    Error,
    Promise,
    PAGE_SIZE,
    moreSeq: 0,
    loadSeq: 0,
    describeLoadError: (label: string, e: unknown) => label + '：' + (e instanceof Error ? e.message : String(e)),
    idOf: (row: { id?: unknown }) => (typeof row?.id === 'string' ? row.id : ''),
    inboxCursorOf: (row: { createTime?: unknown; id?: unknown }) => {
      const createTime = typeof row?.createTime === 'string' ? row.createTime : ''
      const id = typeof row?.id === 'string' ? row.id : ''
      return createTime && id ? encodeInboxCursor(createTime, id) : ''
    },
    reattachExpanded: (prev: unknown) => prev,
    ...h,
    messageApi: {
      listMine: async (count: number, page: number) => {
        requests.push({ count, page })
        // 只挂起「加载更多」（page >= 2），整表 load 必须能立刻完成。
        if (opts.gate && page >= 2) await gate
        if (opts.fail || (opts.failOnce && failures++ === 0)) throw new Error('boom')
        const size = page >= 3 ? 3 : PAGE_SIZE
        return { data: Array.from({ length: size }, (_, i) => ({ id: 'p' + page + '-' + i })) }
      },
      unreadCount: async () => ({ data: { count: 0 } }),
    },
  }
  vm.createContext(sandbox)
  new vm.Script(code).runInContext(sandbox)
  return {
    load: sandbox.module.exports.load,
    loadMore: sandbox.module.exports.loadMore,
    merge: sandbox.module.exports.mergeMessageRows,
    invalidateLoadMore: sandbox.module.exports.invalidateLoadMore,
    retryFailedPage: sandbox.module.exports.retryFailedPage,
    requests,
    loads,
    release,
    ...h,
  }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('消息中心分页（t46/t56/t66）', () => {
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
    expect(h.loadMoreFailed.value, '底部错误行据此显示').toBe(true)
    expect(h.failedPage.value, '显式记录失败页').toBe(2)
  })

  it('底部重试显式回到失败页，成功后清错误并追加', async () => {
    const h = run({ failOnce: true })
    await h.loadMore()
    expect(h.loadError.value).toContain('加载更多消息失败')
    h.retryFailedPage()
    await flush()
    expect(h.requests.map((r) => r.page), '重试必须是失败的那一页，不是 page+1 推断').toEqual([2, 2])
    expect(h.loadError.value).toBe('')
    expect(h.rows.value.length).toBe(PAGE_SIZE * 2)
  })

  it('整表 load() 作废在途的加载更多：旧页不追加、页码不前进', async () => {
    const h = run({ gate: true })
    const task = h.loadMore()
    await flush()
    expect(h.requests.map((r) => r.page)).toEqual([2])
    // 经真实 load() 触发作废（不是直接调 helper）：删掉 load → invalidateLoadMore 接线即红。
    await h.load()
    h.release()
    await task
    expect(h.page.value, '页码不得前进').toBe(1)
    expect(h.rows.value.some((r) => r.id.startsWith('p2-')), '旧页响应必须被丢弃').toBe(false)
    expect(h.loadingMore.value).toBe(false)
  })

  it('整表 load() 清掉旧的加载更多失败态：底部错误行不残留', async () => {
    const h = run({ failOnce: true })
    await h.loadMore()
    expect(h.loadMoreFailed.value).toBe(true)
    await h.load()
    expect(h.loadMoreFailed.value).toBe(false)
    expect(h.failedPage.value).toBe(0)
  })

  it('模板直绑的事件对象不会被当成页码（t67 F1 回归）', async () => {
    const h = run()
    // Vue 的 @tap="loadMore" 会把事件对象作为第一个实参传入。
    await h.loadMore({ type: 'tap' } as unknown as number)
    expect(h.requests).toEqual([{ count: PAGE_SIZE, page: 2 }])
  })

  it('非正整数参数一律回到下一页，显式正整数才指定页', async () => {
    for (const bad of [0, -1, 1.5, Number.NaN, '3' as unknown as number]) {
      const h = run()
      await h.loadMore(bad)
      expect(h.requests, String(bad)).toEqual([{ count: PAGE_SIZE, page: 2 }])
    }
    const h = run()
    await h.loadMore(3)
    expect(h.requests).toEqual([{ count: PAGE_SIZE, page: 3 }])
  })

  it('模板入口显式无参调用 loadMore()，不把事件对象传进页码', () => {
    const line = source.split('\n').find((l) => l.includes('加载更早的消息'))
    expect(line, '缺少加载更早消息入口').toBeTruthy()
    expect(line).toContain('@tap="loadMore()"')
    expect(line).toContain('@keydown.enter.prevent="loadMore()"')
    expect(line).toContain('@keydown.space.prevent="loadMore()"')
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
