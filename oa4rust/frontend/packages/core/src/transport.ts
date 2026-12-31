// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 传输辅助（C10 U3）：中止桥与响应解码。
 *
 * 从 api.ts 拆出：它们不依赖 ApiClient 的私有状态，只依赖错误族（./errors），
 * 可以单独阅读与测试。**不对外导出**（index.ts 不变），公开面零变化。
 */

import { ApiError, extractErrorMessage, httpStatusError } from './errors'

export interface AbortBridge {
  cancelled(): boolean
  dispose(): void
}

/**
 * 把调用方的 signal 桥接到内部 controller：
 * 内部超时只 abort 内部 controller；外部取消会置 `cancelled` 标志，
 * 让 catch 能区分「用户取消」与「超时」。
 */
export function bridgeAbort(signal: AbortSignal | undefined, controller: AbortController): AbortBridge {
  if (!signal) return { cancelled: () => false, dispose: () => {} }
  let cancelled = false
  const onAbort = () => {
    cancelled = true
    controller.abort()
  }
  if (signal.aborted) {
    onAbort()
    return { cancelled: () => true, dispose: () => {} }
  }
  signal.addEventListener('abort', onAbort, { once: true })
  return {
    cancelled: () => cancelled,
    dispose: () => signal.removeEventListener('abort', onAbort),
  }
}

/**
 * 非 2xx 响应：读取错误信封并提取真实业务原因，构造带 payload 的 ApiError。
 * 空 body / 非法 JSON / 非错误信封时回退到既有 HTTP 状态文案，不吞错。
 */
export async function errorEnvelopeError(status: number, statusText?: string, resp?: Response): Promise<ApiError> {
  let payload: unknown
  if (resp) {
    try {
      payload = await resp.json()
    } catch {
      // 空 body 或非法 JSON：回退状态码文案
    }
  }
  const realMessage = extractErrorMessage(payload)
  return realMessage ? new ApiError(realMessage, status, payload) : httpStatusError(status, statusText)
}

/**
 * R282：2xx 响应体非法 JSON 的错误信封归一化。
 * 网关误插 HTML 错误页 / 代理截断 / 空 body 边缘都会让 2xx body 不是合法 JSON；
 * 原生 SyntaxError 会绕过所有 ApiError 判别分支，并把英文技术串突到页面/toast。
 * 与 XHR 通道 uploadWithProgress 的 `new ApiError('malformed JSON response', status)` 同口径。
 */
export async function parseJsonBody<T>(resp: Response): Promise<T> {
  let payload: unknown
  try {
    payload = await resp.json()
  } catch {
    throw new ApiError('malformed JSON response', resp.status)
  }
  // S0：2xx + type:error 是后端业务失败信封，必须在传输层统一拦截；
  // 否则直接调用 core SDK 的调用方会把失败信封当成成功数据。
  const failure = extractErrorMessage(payload)
  if (failure) throw new ApiError(failure, resp.status, payload)
  return payload as T
}
