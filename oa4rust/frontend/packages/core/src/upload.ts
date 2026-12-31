// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 上传传输（C10 U4）：`upload`（fetch/FormData）、`uploadWithProgress`（XHR 真进度）、
 * `uploadBytes`（octet-stream 原始字节）。
 *
 * 从 api.ts 拆出：三者共享同一套错误映射（401 刷新/重放、403、错误信封、非法 JSON），
 * 只依赖 `TransportContext` 暴露的三件事（URL 解析、会话刷新、认证失败构造），
 * 不直接持有 ApiClient 的私有状态。
 *
 * 类型依赖是 **type-only**（`import type`），编译后消失，因此 api.ts ↔ upload.ts
 * 没有运行时循环。
 */

import {
  ApiError,
  AuthenticationError,
  FORBIDDEN_MESSAGE,
  PermissionError,
  RequestCancelledError,
  UPLOAD_FAILURE_MESSAGE,
  UPLOAD_TIMEOUT_MESSAGE,
  extractErrorMessage,
  httpStatusError,
  networkFailure,
} from './errors'
import { bridgeAbort, errorEnvelopeError, parseJsonBody } from './transport'
import type { ApiRequestOptions, ApiResponse } from './api'

/** ApiClient 交给上传/传输函数的上下文：只为这三件事暴露。 */
export interface TransportContext {
  resolveUrl(path: string): URL
  refreshSession(): Promise<void>
  authenticationFailed(cause?: unknown, path?: string): AuthenticationError
}

export async function upload<T>(
  ctx: TransportContext,
  path: string,
  formData: FormData,
  options?: ApiRequestOptions & { timeoutMs?: number; method?: 'POST' | 'PUT' },
  retried = false,
): Promise<ApiResponse<T>> {
  const url = ctx.resolveUrl(path)
  const controller = new AbortController()
  const bridge = bridgeAbort(options?.signal, controller)
  let timeoutId: ReturnType<typeof setTimeout> | null = null
  let timeoutElapsed = false
  if (options?.timeoutMs) {
    timeoutId = setTimeout(() => {
      timeoutElapsed = true
      controller.abort()
    }, options.timeoutMs)
  }
  let resp: Response
  try {
    resp = await fetch(url.toString(), {
      method: options?.method ?? 'POST',
      headers: {
        ...options?.headers,
      },
      body: formData,
      credentials: 'include',
      signal: controller.signal,
    })
  } catch {
    if (bridge.cancelled()) throw new RequestCancelledError()
    if (timeoutElapsed) throw networkFailure(UPLOAD_TIMEOUT_MESSAGE)
    throw networkFailure(UPLOAD_FAILURE_MESSAGE)
  } finally {
    if (timeoutId !== null) clearTimeout(timeoutId)
    bridge.dispose()
  }
  if (!resp.ok) {
    if (resp.status === 401 && options?.requireAuth !== false && !retried) {
      try {
        await ctx.refreshSession()
      } catch (err) {
        throw ctx.authenticationFailed(err)
      }
      return upload<T>(ctx, path, formData, options, true)
    }
    if (resp.status === 401) throw ctx.authenticationFailed()
    if (resp.status === 403) throw new PermissionError(await forbiddenDetail(resp))
    throw await errorEnvelopeError(resp.status, undefined, resp)
  }
  return parseJsonBody<ApiResponse<T>>(resp)
}

/** 文件上传（带真实进度回调；fetch 拿不到上传字节流，走 XHR）。 */
/** t524：403 的可展示原因 = 信封 message，缺失/非法时回退通用文案（错误类型/状态不变）。 */
async function forbiddenDetail(resp: Response): Promise<string> {
  try {
    return extractErrorMessage(await resp.json()) || FORBIDDEN_MESSAGE
  } catch {
    return FORBIDDEN_MESSAGE
  }
}

export function uploadWithProgress<T>(
  ctx: TransportContext,
  path: string,
  formData: FormData,
  onProgress?: (percent: number) => void,
  options?: ApiRequestOptions & { timeoutMs?: number },
): Promise<ApiResponse<T>> {
  return uploadWithProgressOnce<T>(ctx, path, formData, onProgress, options, false)
}

function uploadWithProgressOnce<T>(
  ctx: TransportContext,
  path: string,
  formData: FormData,
  onProgress: ((percent: number) => void) | undefined,
  options: (ApiRequestOptions & { timeoutMs?: number }) | undefined,
  retried: boolean,
): Promise<ApiResponse<T>> {
  return new Promise((resolve, reject) => {
    const url = ctx.resolveUrl(path)
    const xhr = new XMLHttpRequest()
    let cancelled = false
    const onAbort = () => {
      cancelled = true
      xhr.abort()
    }
    const settleResolve = (value: ApiResponse<T>) => {
      options?.signal?.removeEventListener('abort', onAbort)
      resolve(value)
    }
    const settleReject = (error: unknown) => {
      options?.signal?.removeEventListener('abort', onAbort)
      reject(error)
    }
    if (options?.signal) {
      if (options.signal.aborted) {
        settleReject(new RequestCancelledError())
        return
      }
      options.signal.addEventListener('abort', onAbort, { once: true })
    }
    xhr.open('POST', url.toString())
    xhr.withCredentials = true
    for (const [k, v] of Object.entries(options?.headers ?? {})) {
      xhr.setRequestHeader(k, String(v))
    }
    if (options?.timeoutMs) xhr.timeout = options.timeoutMs
    xhr.upload.onprogress = (e) => {
      if (onProgress && e.lengthComputable) {
        onProgress(Math.round((e.loaded / e.total) * 100))
      }
    }
    xhr.onload = () => {
      if (xhr.status === 401 && options?.requireAuth !== false && !retried) {
        ctx.refreshSession()
          .then(() =>
            uploadWithProgressOnce<T>(ctx, path, formData, onProgress, options, true).then(
              settleResolve,
              settleReject,
            ),
          )
          .catch((err) => settleReject(ctx.authenticationFailed(err)))
        return
      }
      if (xhr.status === 401) {
        settleReject(ctx.authenticationFailed())
        return
      }
      if (xhr.status === 403) {
        // t524：XHR 也读了 responseText，保留服务端信封原因，缺失时回退通用文案。
        let detail = ''
        try {
          detail = extractErrorMessage(JSON.parse(xhr.responseText))
        } catch {
          // 空 body 或非法 JSON：用通用文案
        }
        settleReject(new PermissionError(detail || FORBIDDEN_MESSAGE))
        return
      }
      if (xhr.status < 200 || xhr.status >= 300) {
        let errorPayload: unknown
        try {
          errorPayload = JSON.parse(xhr.responseText)
        } catch {
          // 空 body 或非法 JSON：回退状态码文案
        }
        const realMessage = extractErrorMessage(errorPayload)
        settleReject(realMessage ? new ApiError(realMessage, xhr.status, errorPayload) : httpStatusError(xhr.status))
        return
      }
      try {
        const payload: unknown = JSON.parse(xhr.responseText)
        const failure = extractErrorMessage(payload)
        if (failure) settleReject(new ApiError(failure, xhr.status, payload))
        else settleResolve(payload as ApiResponse<T>)
      } catch {
        settleReject(new ApiError('malformed JSON response', xhr.status))
      }
    }
    xhr.onerror = () => settleReject(networkFailure(UPLOAD_FAILURE_MESSAGE))
    xhr.onabort = () => settleReject(cancelled ? new RequestCancelledError() : networkFailure(UPLOAD_FAILURE_MESSAGE))
    xhr.ontimeout = () => settleReject(networkFailure(UPLOAD_TIMEOUT_MESSAGE))
    xhr.send(formData)
  })
}

/**
 * 原始字节流上传（application/octet-stream；o2 文件 API 的 octet 形态，
 * 文件名经 ?fileName= 查询参数传递）。
 */
export async function uploadBytes<T>(
  ctx: TransportContext,
  path: string,
  bytes: Blob | ArrayBuffer | Uint8Array,
  options?: ApiRequestOptions & { timeoutMs?: number; fileName?: string },
  retried = false,
): Promise<ApiResponse<T>> {
  const url = ctx.resolveUrl(path)
  if (options?.fileName) url.searchParams.set('fileName', options.fileName)
  const controller = new AbortController()
  const bridge = bridgeAbort(options?.signal, controller)
  let timeoutId: ReturnType<typeof setTimeout> | null = null
  let timeoutElapsed = false
  if (options?.timeoutMs) {
    timeoutId = setTimeout(() => {
      timeoutElapsed = true
      controller.abort()
    }, options.timeoutMs)
  }
  let resp: Response
  try {
    resp = await fetch(url.toString(), {
      method: 'POST',
      headers: { 'Content-Type': 'application/octet-stream', ...options?.headers },
      body: bytes as Blob,
      credentials: 'include',
      signal: controller.signal,
    })
  } catch {
    if (bridge.cancelled()) throw new RequestCancelledError()
    if (timeoutElapsed) throw networkFailure(UPLOAD_TIMEOUT_MESSAGE)
    throw networkFailure(UPLOAD_FAILURE_MESSAGE)
  } finally {
    if (timeoutId !== null) clearTimeout(timeoutId)
    bridge.dispose()
  }
  if (!resp.ok) {
    if (resp.status === 401 && options?.requireAuth !== false && !retried) {
      try {
        await ctx.refreshSession()
      } catch (err) {
        throw ctx.authenticationFailed(err)
      }
      return uploadBytes<T>(ctx, path, bytes, options, true)
    }
    if (resp.status === 401) throw ctx.authenticationFailed()
    if (resp.status === 403) throw new PermissionError(await forbiddenDetail(resp))
    throw await errorEnvelopeError(resp.status, undefined, resp)
  }
  return parseJsonBody<ApiResponse<T>>(resp)
}
