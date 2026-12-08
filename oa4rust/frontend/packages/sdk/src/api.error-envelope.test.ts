// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * S0：后端 ActionResult 错误信封的提取与非 2xx 真实原因透传。
 * type=error 信封必须被拦截，message/prompt 不得被吞成「HTTP xxx」。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiClient, ApiError, extractErrorMessage } from './api'

function errorEnvelope(message: string, status: number, prompt = 'ExceptionBadRequest'): Response {
  return new Response(
    JSON.stringify({
      type: 'error',
      message,
      date: '2026-01-01 00:00:00',
      spent: 0,
      size: -1,
      count: 0,
      position: 0,
      prompt,
    }),
    { status, headers: { 'Content-Type': 'application/json' } },
  )
}

describe('extractErrorMessage (S0)', () => {
  it('type=error 返回真实 message', () => {
    expect(extractErrorMessage({ type: 'error', message: 'task status is rejected，无法完成' })).toBe(
      'task status is rejected，无法完成',
    )
  })

  it('message 为空时回退 prompt 异常类名', () => {
    expect(extractErrorMessage({ type: 'error', message: '', prompt: 'ExceptionNotFound' })).toBe('ExceptionNotFound')
  })

  it('成功信封与普通对象返回空串，不误判为错误', () => {
    expect(extractErrorMessage({ type: 'success', message: 'ok' })).toBe('')
    expect(extractErrorMessage({ success: true, data: 1 })).toBe('')
    expect(extractErrorMessage(null)).toBe('')
    expect(extractErrorMessage('error')).toBe('')
  })
})

describe('ApiClient 非 2xx 错误信封透传 (S0)', () => {
  beforeEach(() => {
    vi.stubGlobal('window', { location: { origin: 'https://web.example.test' } })
  })
  afterEach(() => {
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('request(): 400 错误信封 → ApiError 携带后端真实 message 与 payload', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(errorEnvelope('task status is rejected，无法完成', 400)))
    const err = await new ApiClient().post('/task/x/complete', {}).catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect(err.status).toBe(400)
    expect(err.message).toBe('task status is rejected，无法完成')
    expect((err as ApiError).payload).toMatchObject({ type: 'error' })
  })

  it('无错误信封的非 2xx 仍回退 HTTP 状态文案（向后兼容）', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(new Response('', { status: 502, statusText: 'Bad Gateway' })),
    )
    const err = await new ApiClient().get('/api/x').catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect(err.message).toContain('502')
    expect(err.message).toContain('Bad Gateway')
  })
})
