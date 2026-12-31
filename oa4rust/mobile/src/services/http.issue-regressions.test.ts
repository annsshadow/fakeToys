// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment node
/**
 * #483/#486/#488/#489/#491 回归：移动端 services/http.ts
 *  - 2xx 解析异常必须转为 Promise rejection，不得在 uni 异步回调中逃逸造成挂起；
 *  - performUpload 复用 parseEnvelope；
 *  - requireAuth:false 的 401 不触发全局会话清理；
 *  - 401 优先透传后端业务 message；
 *  - 并发共享 refresh 失败仅通知一次。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import {
  ApiError,
  AuthenticationError,
  mapi,
  setApiBase,
  setAuthenticationFailureHandler,
} from './http'

interface ReqOpts {
  url: string
  method: string
  data?: unknown
  header: Record<string, string>
  timeout: number
  withCredentials: boolean
  success: (res: { statusCode: number; data: unknown }) => void
  fail: (err: { errMsg?: string }) => void
}
interface UploadOpts {
  url: string
  filePath: string
  name: string
  formData?: Record<string, string>
  header?: Record<string, string>
  success: (res: { statusCode: number; data: unknown }) => void
  fail: (err: { errMsg?: string }) => void
}

function installUni() {
  const requests: ReqOpts[] = []
  const uploads: UploadOpts[] = []
  let reqResponder: ((o: ReqOpts, n: number) => void) | null = null
  let uplResponder: ((o: UploadOpts, n: number) => void) | null = null
  vi.stubGlobal('uni', {
    request: (o: ReqOpts) => { requests.push(o); reqResponder?.(o, requests.length) },
    uploadFile: (o: UploadOpts) => { uploads.push(o); uplResponder?.(o, uploads.length) },
  })
  return {
    requests,
    uploads,
    respondRequest: (fn: (o: ReqOpts, n: number) => void) => (reqResponder = fn),
    respondUpload: (fn: (o: UploadOpts, n: number) => void) => (uplResponder = fn),
    ok: (o: ReqOpts | UploadOpts, data: unknown, status = 200) =>
      (o as ReqOpts & UploadOpts).success({ statusCode: status, data }),
  }
}

type Settled<T> = { state: 'resolved'; value: T } | { state: 'rejected'; error: unknown } | { state: 'pending' }
function observe<T>(promise: Promise<T>, ms = 120): Promise<Settled<T>> {
  return Promise.race([
    promise.then((value): Settled<T> => ({ state: 'resolved', value }), (error): Settled<T> => ({ state: 'rejected', error })),
    new Promise<Settled<T>>((resolve) => setTimeout(() => resolve({ state: 'pending' }), ms)),
  ])
}

let uni: ReturnType<typeof installUni>
beforeEach(() => {
  setApiBase('')
  setAuthenticationFailureHandler(null)
  uni = installUni()
})
afterEach(() => {
  vi.unstubAllGlobals()
})

describe('#483 performRequest 2xx 解析异常必须 reject 而非挂起', () => {
  it('2xx malformed JSON → ApiError(malformed JSON response) 且 Promise settle', async () => {
    uni.respondRequest((o) => uni.ok(o, '<!DOCTYPE html><html>Bad Gateway</html>', 200))
    const result = await observe(mapi.get('/login'))
    expect(result.state, '解析抛错逃逸异步回调会导致 Promise 永不 settle').toBe('rejected')
    if (result.state === 'rejected') {
      expect(result.error).toBeInstanceOf(ApiError)
      expect((result.error as ApiError).status).toBe(200)
      expect((result.error as ApiError).message).toBe('malformed JSON response')
    }
  })

  it('2xx type:error 信封 → ApiError 携带后端 message 且 Promise settle', async () => {
    uni.respondRequest((o) => uni.ok(o, JSON.stringify({ type: 'error', message: '用户不存在' }), 200))
    const result = await observe(mapi.post('/authentication/login', {}, { requireAuth: false }))
    expect(result.state, '2xx 错误信封不得让 await 永久挂起').toBe('rejected')
    if (result.state === 'rejected') {
      expect(result.error).toBeInstanceOf(ApiError)
      expect((result.error as ApiError).message).toBe('用户不存在')
    }
  })
})

describe('#488 performUpload 复用 parseEnvelope', () => {
  it('2xx type:error → reject ApiError 并携带业务 message', async () => {
    uni.respondUpload((o) => uni.ok(o, JSON.stringify({ type: 'error', message: '文件大小超限' }), 200))
    const err = await mapi.upload('/attachment/upload', '/tmp/a.png').catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect((err as ApiError).message).toBe('文件大小超限')
  })

  it('2xx malformed JSON → reject ApiError，不把原始字符串当成功值', async () => {
    uni.respondUpload((o) => uni.ok(o, 'plain-bytes', 200))
    const err = await mapi.upload('/attachment/upload', '/tmp/a.bin').catch((e) => e)
    expect(err).toBeInstanceOf(ApiError)
    expect((err as ApiError).status).toBe(200)
    expect((err as ApiError).message).toBe('malformed JSON response')
  })
})

describe('#486 requireAuth:false 的 401 不得触发全局会话过期', () => {
  it('普通请求 requireAuth:false → handler 0 次', async () => {
    const handler = vi.fn()
    setAuthenticationFailureHandler(handler)
    uni.respondRequest((o) => uni.ok(o, undefined, 401))
    const err = await mapi.post('/authentication/login', {}, { requireAuth: false }).catch((e) => e)
    expect(err).toBeInstanceOf(AuthenticationError)
    expect(handler).toHaveBeenCalledTimes(0)
  })

  it('上传 requireAuth:false → handler 0 次', async () => {
    const handler = vi.fn()
    setAuthenticationFailureHandler(handler)
    uni.respondUpload((o) => uni.ok(o, undefined, 401))
    const err = await mapi.upload('/upload', '/tmp/a.png', { requireAuth: false }).catch((e) => e)
    expect(err).toBeInstanceOf(AuthenticationError)
    expect(handler).toHaveBeenCalledTimes(0)
  })

  it('已认证请求 401 → handler 1 次', async () => {
    const handler = vi.fn()
    setAuthenticationFailureHandler(handler)
    uni.respondRequest((o) => uni.ok(o, undefined, 401))
    const err = await mapi.get('/secret').catch((e) => e)
    expect(err).toBeInstanceOf(AuthenticationError)
    expect(handler).toHaveBeenCalledTimes(1)
  })
})

describe('#489 401 业务原因透传', () => {
  it('requireAuth:false 的 401 携带业务 message 时优先展示该原因', async () => {
    uni.respondRequest((o) => uni.ok(o, { type: 'error', message: '密码错误，请重新输入' }, 401))
    const err = await mapi.post('/authentication/login', {}, { requireAuth: false }).catch((e) => e)
    expect(err).toBeInstanceOf(AuthenticationError)
    expect((err as AuthenticationError).status).toBe(401)
    expect((err as AuthenticationError).message).toContain('密码错误，请重新输入')
  })

  it('无业务 message 时回退会话过期文案', async () => {
    uni.respondRequest((o) => uni.ok(o, undefined, 401))
    const err = await mapi.post('/authentication/login', {}, { requireAuth: false }).catch((e) => e)
    expect((err as AuthenticationError).message).toBe('Session expired, please login again')
  })

  it('刷新后重试仍 401 且带业务原因时透传后端 message', async () => {
    const handler = vi.fn()
    setAuthenticationFailureHandler(handler)
    const seen = new Map<string, number>()
    uni.respondRequest((o) => {
      if (o.url === '/authentication/refresh') { uni.ok(o, undefined); return }
      seen.set(o.url, (seen.get(o.url) ?? 0) + 1)
      uni.ok(o, { type: 'error', message: '账号已锁定' }, 401)
    })
    const err = await mapi.get('/secret').catch((e) => e)
    expect(err).toBeInstanceOf(AuthenticationError)
    expect((err as AuthenticationError).message).toContain('账号已锁定')
    expect(handler).toHaveBeenCalledTimes(1)
  })
})

describe('#491 并发 refresh 非认证失败只通知一次', () => {
  it('3 个并发请求共享 refresh 且 refresh 返回 500 → handler 仅 1 次且全部 reject', async () => {
    const handler = vi.fn()
    setAuthenticationFailureHandler(handler)
    uni.respondRequest((o) => {
      if (o.url === '/authentication/refresh') uni.ok(o, undefined, 500)
      else uni.ok(o, undefined, 401)
    })
    const results = await Promise.all([
      observe(mapi.get('/a')),
      observe(mapi.get('/b')),
      observe(mapi.get('/c')),
    ])
    expect(uni.requests.filter((r) => r.url === '/authentication/refresh')).toHaveLength(1)
    expect(handler, '同一次 refresh 失败不得重复清用户态/弹窗').toHaveBeenCalledTimes(1)
    for (const r of results) {
      expect(r.state).toBe('rejected')
      if (r.state === 'rejected') expect(r.error).toBeInstanceOf(AuthenticationError)
    }
  })
})
