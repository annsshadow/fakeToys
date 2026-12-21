// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t46 · 消息中心分页：此前只拉最近 20 条，更早的消息不可达。
 *
 * 抽取真实 invalidateLoadMore/mergeMessageRows/loadMore/retryFailedPage 片段，在 vm 驱动：
 * 追加去重、短页即到底、并发只发一次、失败保留已有行并在底部可重试、整表重载作废在途页。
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
  const start = body.indexOf('function invalidateLoadMore')
  expect(start, 'message.vue 必须有 invalidateLoadMore').toBeGreaterThan(-1)
  const end = body.indexOf('async function markRead', start)
  expect(end, 'loadMore 之后必须有 markRead 边界').toBeGreaterThan(start)
  const js = (
    await transformWithEsbuild(body.slice(start, end), 't46-message.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  code = `${js}\nmodule.exports = { loadMore, mergeMessageRows, invalidateLoadMore, retryFailedPage }`
})

interface Harness {
  loadMore: () => Promise<void>
  merge: (existing: Array<{ id: string }>, incoming: Array<{ id: string }>) => Array<{ id: string }>
  rows: { value: Array<{ id: string }> }
  hasMore: { value: boolean }
  page: { value: number }
  loadingMore: { value: boolean }
  loadError: { value: string }
  loadMoreFailed: { value: boolean }
  requests: Array<{ count: number; page: number }>
  loads: number
  invalidateLoadMore: () => void
  retryFailedPage: () => void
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
    loadError: { value: '' },
    loadMoreFailed: { value: false },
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
    load: () => {
      loads += 1
    },
    ...h,
    messageApi: {
      listMine: async (count: number, page: number) => {
        requests.push({ count, page })
        if (opts.gate) await gate
        if (opts.fail || (opts.failOnce && failures++ === 0)) throw new Error('boom')
        // 第 2 页满页、第 3 页短页：验证 hasMore 的计算。
        const size = page >= 3 ? 3 : PAGE_SIZE
        return { data: Array.from({ length: size }, (_, i) => ({ id: 'p' + page + '-' + i })) }
      },
    },
  }
  vm.createContext(sandbox)
  new vm.Script(code).runInContext(sandbox)
  return {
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
    expect(h.loadMoreFailed.value, '底部错误行据此显示').toBe(true)
  })

  it('底部重试只重试失败的那一页，成功后清错误并追加', async () => {
    const h = run({ failOnce: true })
    await h.loadMore()
    expect(h.loadError.value).toContain('加载更多消息失败')
    h.retryFailedPage()
    await flush()
    expect(h.requests.map((r) => r.page), '重试必须是同一页，不是 page+1').toEqual([2, 2])
    expect(h.loadError.value).toBe('')
    expect(h.rows.value.length).toBe(PAGE_SIZE * 2)
  })

  it('整表重载作废在途的加载更多：旧页不追加、页码不前进', async () => {
    const h = run({ gate: true })
    const task = h.loadMore()
    await flush()
    h.invalidateLoadMore()
    h.release()
    await task
    expect(h.rows.value.length, '旧页不得追加').toBe(PAGE_SIZE)
    expect(h.page.value, '页码不得前进').toBe(1)
    expect(h.loadingMore.value).toBe(false)
  })

  it('已有行时错误行在列表底部可见（不只靠空列表横幅）', () => {
    const tpl = source.slice(source.indexOf('<template>'))
    const blockStart = tpl.indexOf('class="load-more"')
    expect(blockStart, '必须有底部加载区').toBeGreaterThan(-1)
    const block = tpl.slice(blockStart, tpl.indexOf('</template>', blockStart))
    expect(block).toContain('v-else-if="loadError"')
    expect(block).toContain('@tap="retryFailedPage"')
    // 顶部横幅仍只服务空列表：有行时的可见性只能靠底部错误行。
    expect(tpl).toContain('v-else-if="rows.length === 0 && loadError"')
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
