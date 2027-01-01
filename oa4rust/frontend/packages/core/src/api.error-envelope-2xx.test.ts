// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * #487：2xx + type:error 业务失败信封必须在传输层统一拦截，
 * 不能把失败信封当成功数据透传给直接调用 core SDK 的调用方。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ApiClient, ApiError } from './api'

const ERROR_BODY = { type: 'error', message: '用户不存在', prompt: 'ExceptionBadRequest' }
const SUCCESS_BODY = { success: true, data: { id: 'ok' } }

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  })
}

class FakeXHR {
  static instances: FakeXHR[] = []
  upload = { onprogress: null }
  onload: (() => void) | null = null
  onerror: (() => void) | null = null
  ontimeout: (() => void) | null = null
  withCredentials = false
  status = 200
  responseText = ''
  timeout = 0
  open() { FakeXHR.instances.push(this) }
  setRequestHeader() {}
  send() {}
  complete(status: number, text: string) { this.status = status; this.responseText = text; this.onload?.() }
}

let client: ApiClient
beforeEach(() => {
  FakeXHR.instances = []
  vi.stubGlobal('window', { location: { origin: 'https://web.example.test' } })
  vi.stubGlobal('XMLHttpRequest', FakeXHR as unknown as typeof XMLHttpRequest)
  client = new ApiClient()
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('core 2xx + type:error 信封守卫', () => {
  it('get() 收到 200 type:error → ApiError 携带后端 message 与 payload', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(ERROR_BODY, 200)))
    const err = await client.get('/person/icon/someone').catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect((err as ApiError).status).toBe(200)
    expect((err as ApiError).message).toBe('用户不存在')
    expect((err as ApiError).payload).toMatchObject({ type: 'error' })
  })

  it('post() 收到 200 type:error → ApiError', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(ERROR_BODY, 200)))
    const err = await client.post('/task/x/complete', {}).catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect((err as ApiError).message).toBe('用户不存在')
  })

  it('upload() 收到 200 type:error → ApiError', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(ERROR_BODY, 200)))
    const err = await client.upload('/api/upload', new FormData()).catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect((err as ApiError).message).toBe('用户不存在')
  })

  it('uploadBytes() 收到 200 type:error → ApiError', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(ERROR_BODY, 200)))
    const err = await client.uploadBytes('/api/upload/bytes', new Uint8Array([1])).catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect((err as ApiError).message).toBe('用户不存在')
  })

  it('uploadWithProgress() XHR 通道收到 200 type:error → ApiError', async () => {
    const p = client.uploadWithProgress('/api/upload', new FormData())
    FakeXHR.instances[0].complete(200, JSON.stringify(ERROR_BODY))
    const err = await p.catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect((err as ApiError).status).toBe(200)
    expect((err as ApiError).message).toBe('用户不存在')
  })

  it('2xx type:success 正常返回，不被误拦', async () => {
    vi.stubGlobal('fetch', vi.fn().mockResolvedValue(jsonResponse(SUCCESS_BODY, 200)))
    await expect(client.get('/api/data')).resolves.toEqual(SUCCESS_BODY)
  })
})
