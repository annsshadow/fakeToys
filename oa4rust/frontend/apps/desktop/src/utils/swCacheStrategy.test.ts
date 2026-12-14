// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * C6：Service Worker fetch 策略回归测试。
 *
 * 直接加载 public/sw.js，桩掉 self/caches/fetch，验证：
 *  - API / 带认证头的请求 network-only：既不 cache.put，也不断网回退缓存
 *  - 带 hash 的静态产物仍 network-first + 写缓存（保住唯一真实离线收益）
 *  - 入口资源（index.html）不写运行时缓存
 *  - CACHE_NAME 带版本号（发版即清旧缓存）
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

type FetchHandler = (event: any) => void

let fetchHandler: FetchHandler | null = null
let cachePut: ReturnType<typeof vi.fn>
let cachesMatch: ReturnType<typeof vi.fn>

function loadSW() {
  fetchHandler = null
  const listeners: Record<string, ((e: any) => void)[]> = {}
  const swSelf = {
    location: { origin: 'https://example.test' },
    addEventListener: vi.fn((type: string, fn: (e: any) => void) => {
      ;(listeners[type] ??= []).push(fn)
      if (type === 'fetch') fetchHandler = fn
    }),
    skipWaiting: vi.fn(),
    clients: { claim: vi.fn() },
  }
  vi.stubGlobal('self', swSelf)
  vi.stubGlobal('caches', {
    open: vi.fn().mockResolvedValue({ addAll: vi.fn(), put: cachePut }),
    keys: vi.fn().mockResolvedValue([]),
    delete: vi.fn().mockResolvedValue(true),
    match: cachesMatch,
  })
  const src = readFileSync(resolve(__dirname, '../../public/sw.js'), 'utf-8')
  // 以 new Function 执行，注入 self/caches/fetch/URL 全局
  const run = new Function('self', 'caches', 'fetch', 'URL', src)
  run(swSelf, (globalThis as any).caches, vi.fn(), URL)
  return { listeners, swSelf }
}

function mkRequest(url: string, headers: Record<string, string> = {}) {
  return {
    method: 'GET',
    url,
    headers: {
      has: (k: string) => k in headers,
      ...headers,
    },
  }
}

beforeEach(() => {
  cachePut = vi.fn().mockResolvedValue(undefined)
  cachesMatch = vi.fn().mockResolvedValue(new Response('cached'))
})

afterEach(() => {
  vi.unstubAllGlobals()
})

describe('sw.js fetch 策略（C6）', () => {
  it('API 请求 network-only：不 respondWith（既不写缓存也不回退）', () => {
    loadSW()
    const respondWith = vi.fn()
    fetchHandler!({ request: mkRequest('https://example.test/oa4rust/api/who'), respondWith })
    expect(respondWith).not.toHaveBeenCalled()
    expect(cachePut).not.toHaveBeenCalled()
  })

  it('带 Authorization / Cookie 头的请求 network-only', () => {
    loadSW()
    const respondWith = vi.fn()
    fetchHandler!({ request: mkRequest('https://example.test/data', { authorization: 'Bearer x' }), respondWith })
    fetchHandler!({ request: mkRequest('https://example.test/data', { cookie: 'a=b' }), respondWith })
    expect(respondWith).not.toHaveBeenCalled()
    expect(cachePut).not.toHaveBeenCalled()
  })

  it('入口资源 index.html 不写运行时缓存', () => {
    loadSW()
    const respondWith = vi.fn()
    fetchHandler!({ request: mkRequest('https://example.test/oa4rust/index.html'), respondWith })
    expect(respondWith).not.toHaveBeenCalled()
    expect(cachePut).not.toHaveBeenCalled()
  })

  it('带 Vite 风格 hash 的静态产物 network-first + 写缓存（含大写/内部 dash）', async () => {
    loadSW()
    const networkResponse = { clone: () => ({ body: 'x' }) }
    const fetchMock = vi.fn().mockResolvedValue(networkResponse)
    vi.stubGlobal('fetch', fetchMock)
    // 重新加载以捕获新的 fetch 桩
    const src = readFileSync(resolve(__dirname, '../../public/sw.js'), 'utf-8')
    fetchHandler = null
    const swSelf = { location: { origin: 'https://example.test' }, addEventListener: (t: string, fn: any) => { if (t === 'fetch') fetchHandler = fn }, skipWaiting: vi.fn(), clients: { claim: vi.fn() } }
    new Function('self', 'caches', 'fetch', 'URL', src)(swSelf, (globalThis as any).caches, fetchMock, URL)

    const respondWith = vi.fn()
    fetchHandler!({ request: mkRequest('https://example.test/oa4rust/assets/index-DaCQLTBW.js'), respondWith })
    expect(respondWith).toHaveBeenCalledTimes(1)
    await respondWith.mock.calls[0][0]
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(cachePut).toHaveBeenCalledTimes(1)
  })

  it('带 hash 静态产物 fetch 失败 → caches.match() 命中返回缓存（离线核心回退分支）', async () => {
    loadSW()
    // fetch 失败（离线），beforeEach 已让 cachesMatch resolve('cached')
    const fetchMock = vi.fn().mockRejectedValue(new Error('offline'))
    // 复用上一用例的重载模式：捕获 reject 桩，沿用全局 caches stub 的 match
    const src = readFileSync(resolve(__dirname, '../../public/sw.js'), 'utf-8')
    fetchHandler = null
    const swSelf = { location: { origin: 'https://example.test' }, addEventListener: (t: string, fn: any) => { if (t === 'fetch') fetchHandler = fn }, skipWaiting: vi.fn(), clients: { claim: vi.fn() } }
    new Function('self', 'caches', 'fetch', 'URL', src)(swSelf, (globalThis as any).caches, fetchMock, URL)

    const respondWith = vi.fn()
    fetchHandler!({ request: mkRequest('https://example.test/oa4rust/assets/index-DaCQLTBW.js'), respondWith })
    expect(respondWith).toHaveBeenCalledTimes(1)
    const resolved = await respondWith.mock.calls[0][0]
    expect(await resolved.text()).toBe('cached')
    expect(fetchMock).toHaveBeenCalledTimes(1)
    expect(cachesMatch).toHaveBeenCalledTimes(1)
    // 网络失败路径不应写缓存
    expect(cachePut).not.toHaveBeenCalled()
  })

  it('无 hash 的资源名不走缓存（避免把可变资源永久钉住）', () => {
    loadSW()
    const respondWith = vi.fn()
    fetchHandler!({ request: mkRequest('https://example.test/oa4rust/assets/logo.png'), respondWith })
    expect(respondWith).not.toHaveBeenCalled()
    expect(cachePut).not.toHaveBeenCalled()
  })

  it('CACHE_NAME 含版本号（非固定 v1）', () => {
    const src = readFileSync(resolve(__dirname, '../../public/sw.js'), 'utf-8')
    expect(src).toMatch(/const CACHE_NAME = 'oa4rust-v\d+'/)
    expect(src).not.toContain("const CACHE_NAME = 'oa4rust-v1'")
  })
})
