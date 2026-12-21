// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t96 · 消息中心游标续页：顶部插入新消息时不再跳条/重复，失败重试仍取同一游标。
 *
 * 抽取 message.vue 真实 load/loadMore/retryFailedPage 片段在 vm 里驱动，
 * 用带 keyset 语义的假服务端（create_time DESC, id DESC + cursor=末行 id）
 * 模拟「读完第 1 页后插入一条新消息」，断言续页覆盖旧第 2 页全部行且零重复。
 */
import { readFileSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import { transformWithEsbuild } from 'vite'
import { beforeEach, describe, expect, it } from 'vitest'
import { decodeInboxCursor, encodeInboxCursor } from '../../utils/inboxCursor'

const here = path.dirname(fileURLToPath(import.meta.url))
const source = readFileSync(path.join(here, 'message.vue'), 'utf8')
const services = readFileSync(path.join(here, '../../services/index.ts'), 'utf8')
const PAGE_SIZE = Number(/const PAGE_SIZE = (\d+)/.exec(source)?.[1] ?? 20)

let code = ''

beforeEach(async () => {
  const open = source.indexOf('>', source.indexOf('<script setup'))
  const close = source.indexOf('</script>', open)
  const body = source.slice(open + 1, close)
  const start = body.indexOf('async function load(')
  const end = body.indexOf('async function markRead', start)
  expect(start, 'message.vue 必须有 load').toBeGreaterThan(-1)
  expect(end, 'load 之后必须有 markRead 边界').toBeGreaterThan(start)
  const js = (
    await transformWithEsbuild(body.slice(start, end), 't96-message-cursor.ts', {
      loader: 'ts',
      format: 'cjs',
      target: 'es2022',
    })
  ).code
  code = `${js}\nmodule.exports = { load, loadMore, retryFailedPage, invalidateLoadMore }`
})

interface ServerRow { id: string; createTime: string }

/** 模拟后端 INBOX_KEYSET：create_time DESC, id DESC；cursor=自包含复合键（兼容旧 id 游标）。 */
function keysetPage(all: ServerRow[], count: number, cursor: string): ServerRow[] {
  const sorted = [...all].sort((a, b) =>
    b.createTime.localeCompare(a.createTime) || b.id.localeCompare(a.id),
  )
  if (!cursor) return sorted.slice(0, count)
  const parsed = decodeInboxCursor(cursor)
  if (parsed) {
    // 自包含复合键：不查游标行是否仍存在（硬删后仍可续页）。
    const head = sorted.filter(
      (r) =>
        r.createTime < parsed.createTime ||
        (r.createTime === parsed.createTime && r.id < parsed.id),
    )
    return head.slice(0, count)
  }
  const anchor = sorted.findIndex((r) => r.id === cursor)
  const head = anchor < 0 ? [] : sorted.slice(anchor + 1)
  return head.slice(0, count)
}

function run(opts: { initial?: ServerRow[]; failOnce?: boolean } = {}) {
  const server = opts.initial ?? Array.from({ length: 45 }, (_, i) => ({
    id: 'm' + String(i + 1).padStart(2, '0'),
    createTime: '2026-01-01 00:' + String(i + 1).padStart(2, '0') + ':00',
  }))
  const calls: Array<{ api: 'listMine' | 'listMineByCursor'; count: number; page?: number; cursor?: string }> = []
  let failures = 0
  const h = {
    rows: { value: [] as ServerRow[] },
    hasMore: { value: false },
    page: { value: 1 },
    cursor: { value: '' },
    loadingMore: { value: false },
    loading: { value: false },
    loaded: { value: false },
    loadError: { value: '' },
    loadMoreFailed: { value: false },
    failedPage: { value: 0 },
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
        calls.push({ api: 'listMine', count, page })
        return { data: page === 1 || page === undefined ? keysetPage(server, count, '') : [] }
      },
      listMineByCursor: async (count: number, cursor: string) => {
        calls.push({ api: 'listMineByCursor', count, cursor })
        if (opts.failOnce && failures++ === 0) throw new Error('boom')
        return { data: keysetPage(server, count, cursor) }
      },
      unreadCount: async () => ({ data: { count: 0 } }),
    },
  }
  vm.createContext(sandbox)
  new vm.Script(code).runInContext(sandbox)
  return {
    load: sandbox.module.exports.load,
    loadMore: sandbox.module.exports.loadMore,
    retryFailedPage: sandbox.module.exports.retryFailedPage,
    calls,
    server,
    ...h,
  }
}

async function flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve()
}

describe('消息中心游标续页（t96）', () => {
  it('services 提供 listMineByCursor 并透传 encodeURIComponent 游标', () => {
    expect(services).toContain('listMineByCursor: (count = 20, cursor?: string) =>')
    expect(services).toContain('?cursor=${encodeURIComponent(cursor)}')
    expect(services).toContain('listMine: (count = 20, page = 1) =>')
  })

  it('复合游标与后端编解码向量一致，损坏游标被拒绝', () => {
    const vector = 'c1_MjAwMC0wMS0wMSAwMDowMTowMAB0MTAyLWN1ci1tMDQ'
    expect(encodeInboxCursor('2000-01-01 00:01:00', 't102-cur-m04')).toBe(vector)
    expect(decodeInboxCursor(vector)).toEqual({
      createTime: '2000-01-01 00:01:00',
      id: 't102-cur-m04',
    })
    for (const bad of ['c1_!!!', 'c1_YWJj', 'c1_AAAA', 'c1_', 't102-cur-m04']) {
      expect(decodeInboxCursor(bad)).toBeNull()
    }
  })

  it('读完第 1 页后顶部插入新消息，游标续页不跳条、不重复', async () => {
    const h = run()
    await h.load()
    expect(h.rows.value.map((r) => r.id)).toEqual(
      Array.from({ length: PAGE_SIZE }, (_, i) => 'm' + String(45 - i).padStart(2, '0')),
    )
    expect(h.cursor.value, '首页满页须记录末行复合键作游标').toBe(
      encodeInboxCursor('2026-01-01 00:26:00', 'm26'),
    )
    // 在顶部插入更新的消息（offset 分页会因此把第 2 页整体下移一条而漏掉 m25）
    h.server.push({ id: 'm-new', createTime: '2026-01-02 00:00:00' })
    await h.loadMore()
    const ids = h.rows.value.map((r) => r.id)
    // 续页严格从游标 m26 之后开始：顶部新插入的 m-new 不进入已加载的旧序列，
    // 且最关键的第 2 页首行 m25 不得被 offset 推移漏掉。
    expect(ids.slice(PAGE_SIZE)).toEqual(
      Array.from({ length: PAGE_SIZE }, (_, i) => 'm' + String(25 - i).padStart(2, '0')),
    )
    expect(ids, '旧序列不得混入新插入行').not.toContain('m-new')
    expect(new Set(ids).size, '不得重复').toBe(ids.length)
    expect(h.calls.filter((c) => c.api === 'listMineByCursor')).toHaveLength(1)
  })

  it('游标续页失败后重试必须复用同一游标，不跳过任何行', async () => {
    const h = run({ failOnce: true })
    await h.load()
    const firstCursor = h.cursor.value
    await h.loadMore()
    expect(h.loadMoreFailed.value).toBe(true)
    expect(h.cursor.value, '失败不得推进游标').toBe(firstCursor)
    h.retryFailedPage()
    await flush()
    expect(h.loadMoreFailed.value).toBe(false)
    expect(h.calls.filter((c) => c.api === 'listMineByCursor').map((c) => c.cursor)).toEqual([
      firstCursor,
      firstCursor,
    ])
    expect(h.rows.value).toHaveLength(PAGE_SIZE * 2)
  })

  it('上一页末行被硬删后复合游标仍可续页，不空页/不跳条/不重复', async () => {
    const h = run()
    await h.load()
    const cursor = h.cursor.value
    // 硬删第 1 页末行及其相邻行（旧 id 游标会因此提前空页）。
    h.server.splice(0, h.server.length, ...h.server.filter((r) => !['m26', 'm25', 'm24'].includes(r.id)))
    await h.loadMore()
    const got = h.rows.value.map((r) => r.id)
    expect(got.slice(PAGE_SIZE)).toEqual(
      Array.from({ length: PAGE_SIZE }, (_, i) => 'm' + String(23 - i).padStart(2, '0')),
    )
    expect(new Set(got).size, '不得重复').toBe(got.length)
    expect(h.calls.filter((c) => c.api === 'listMineByCursor')[0].cursor).toBe(cursor)
  })

  it('尾页短页后清空游标且 hasMore=false，不再发请求', async () => {
    const h = run({ initial: Array.from({ length: 25 }, (_, i) => ({ id: 'm' + i, createTime: '2026-01-01 00:' + i })) })
    await h.load()
    await h.loadMore()
    expect(h.rows.value).toHaveLength(25)
    expect(h.hasMore.value).toBe(false)
    expect(h.cursor.value).toBe('')
    await h.loadMore()
    expect(h.calls.filter((c) => c.api === 'listMineByCursor')).toHaveLength(1)
  })
})
