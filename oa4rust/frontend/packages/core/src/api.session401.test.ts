// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 401 → refresh → 失败 → 登出 的 fetch 级回归（t665）。
 *
 * 既有编排（request.ts:75-87、api.ts:105-148）：
 *   - 普通请求 401：`shouldRefreshSession(requireAuth, retried, isRefreshRequest)` 为真 →
 *     `refreshSession()`（POST /authentication/refresh，requireAuth:false，单飞 Promise）→
 *     带 `retried: true` 重放一次；
 *   - 刷新端点自身 401：`isRefreshRequest` 为真 ⇒ 不再刷新，走 `authenticationFailed`；
 *   - `authenticationFailed`（api.ts:132-138）：cause 已是 AuthenticationError 时原样透传
 *     （同一次失败只通知一次），否则调用 `authenticationFailureHandler`（登出/清会话）。
 */

import { afterEach, describe, expect, it, vi } from 'vitest'

import { ApiClient } from './api'
import { AuthenticationError } from './errors'

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'content-type': 'application/json' },
  })
}

function setup() {
  // resolveUrl 用 window.location.origin（api.ts:102）；node 环境需要显式提供。
  vi.stubGlobal('window', { location: { origin: 'http://localhost' } })
  const client = new ApiClient('/oa4rust-api')
  const onAuthFailure = vi.fn()
  client.setAuthenticationFailureHandler(onAuthFailure)
  const calls: string[] = []
  return { client, onAuthFailure, calls }
}

describe('401 → refresh → 重试/登出（fetch 级）', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('a) 普通请求 401 → refresh 恰好一次 → 重试成功，不登出', async () => {
    const { client, onAuthFailure, calls } = setup()
    let dataCalls = 0
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string | URL) => {
        const u = String(url)
        calls.push(u)
        if (u.endsWith('/authentication/refresh')) return jsonResponse({ data: null })
        dataCalls += 1
        if (dataCalls === 1) return jsonResponse({ error: 'session expired' }, 401)
        return jsonResponse({ data: { ok: 1 } })
      }),
    )

    const resp = await client.get<{ ok: number }>('/data/list')
    expect(resp.data).toEqual({ ok: 1 })
    expect(calls.filter((c) => c.endsWith('/authentication/refresh'))).toHaveLength(1)
    expect(onAuthFailure).not.toHaveBeenCalled()
  })

  it('b) 401 → refresh 也 401 → 只刷新一次、登出回调恰好一次、原请求 reject', async () => {
    const { client, onAuthFailure, calls } = setup()
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string | URL) => {
        calls.push(String(url))
        return jsonResponse({ error: 'unauthorized' }, 401)
      }),
    )

    await expect(client.get('/data/list')).rejects.toBeInstanceOf(AuthenticationError)
    // 刷新端点自身 401 不得再触发第二次 refresh。
    expect(calls.filter((c) => c.endsWith('/authentication/refresh'))).toHaveLength(1)
    // 同一次失败只通知上层一次（否则 handler 弹两条 toast / 登出两次）。
    expect(onAuthFailure).toHaveBeenCalledTimes(1)
  })

  it('c) 登录类端点 401 → 不触发 refresh，错误直接上抛', async () => {
    const { client, calls } = setup()
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string | URL) => {
        calls.push(String(url))
        return jsonResponse({ error: 'invalid credentials' }, 401)
      }),
    )

    await expect(
      client.post('/authentication/login', { credential: 'u', password: 'p' }, { requireAuth: false }),
    ).rejects.toBeInstanceOf(AuthenticationError)
    expect(calls.some((c) => c.endsWith('/authentication/refresh'))).toBe(false)
  })
})
