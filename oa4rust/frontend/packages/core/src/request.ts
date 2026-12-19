// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * `ApiClient.request()` 的实现（C10 U6）。
 *
 * 抽出来的是**编排**：URL/参数/头/体 → 超时与取消桥 → fetch → 401 刷新与重试
 * → 错误分档 → 响应解码。`ApiClient` 只保留公开方法与持有者（`refreshPromise`、
 * 认证失败回调），通过 `RequestRuntime` 适配器把三件事交给本模块。
 *
 * 为什么用适配器而不是把 `resolveUrl` / `refreshSession` / `authenticationFailed`
 * 改成 public：那会扩大 `ApiClient` 的公开 API，而 C10 的约束是导出面零变化。
 */

import {
  ApiError,
  AuthenticationError,
  FORBIDDEN_MESSAGE,
  NETWORK_FAILURE_MESSAGE,
  PermissionError,
  RequestCancelledError,
  networkFailure,
} from './errors'
import { bridgeAbort, errorEnvelopeError, parseJsonBody } from './transport'
import type { ApiRequestOptions, ApiResponse } from './api'

/**
 * 默认请求超时（R133）。与移动端 `uni.request` 的 30s 对齐：
 * 服务端/网络一直不响应时，前端不能无限等（否则列表永远停在 loading，表现为白屏）。
 * 上传接口仍按需显式传 `timeoutMs`：大文件上传不该被 30s 误杀。
 */
const DEFAULT_TIMEOUT_MS = 30_000

/** `request()` 需要的宿主能力（由 `ApiClient` 提供，不对外导出）。 */
export interface RequestRuntime {
  /** 解析相对/绝对路径为 URL（含子路径前缀） */
  resolveUrl(path: string): URL
  /** 刷新会话；并发调用由宿主合并成同一个 Promise */
  refreshSession(): Promise<void>
  /** 认证失败的唯一出口（通知上层并构造错误） */
  authenticationFailed(cause?: unknown, path?: string): AuthenticationError
  /** 这个路径是不是刷新端点（刷新自身 401 时不得再刷新） */
  isRefreshRequest(path: string): boolean
  /**
   * 浏览器会话的凭据策略。由宿主声明（cookie-only，见 sdk 的 auth 回归），
   * 本模块只负责把它带进 fetch init。
   */
  credentials: RequestCredentials
}

/** `request()` 的选项：公开选项 + 请求体 + 「已重试过一次」内部标记。 */
export type RequestOptions = ApiRequestOptions & { body?: unknown; retried?: boolean }

/**
 * 发起一次请求并归一化为 `ApiResponse<T>`。
 *
 * 行为与拆分前逐条相同：超时映射成 `ApiError('请求超时', 0)`；调用方取消是
 * `RequestCancelledError`；网络失败是 `networkFailure`；401 在有会话语义的路径上
 * 先刷新再重试一次；403 是 `PermissionError`；其余非 2xx 走错误信封。
 */
export async function requestWithRuntime<T>(
  runtime: RequestRuntime,
  method: string,
  path: string,
  options?: RequestOptions,
): Promise<ApiResponse<T>> {
  const url = runtime.resolveUrl(path)
  if (options?.params) {
    for (const [k, v] of Object.entries(options.params)) {
      url.searchParams.set(k, v)
    }
  }

  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...options?.headers,
  }

  const init: RequestInit = {
    method,
    headers,
    credentials: runtime.credentials,
  }

  if (options?.body !== null && options?.body !== undefined && method !== 'GET') {
    init.body = JSON.stringify(options.body)
  }

  const controller = new AbortController()
  const bridge = bridgeAbort(options?.signal, controller)
  const timeoutId = setTimeout(() => controller.abort(), options?.timeoutMs ?? DEFAULT_TIMEOUT_MS)

  let resp: Response
  try {
    resp = await fetch(url.toString(), { ...init, signal: controller.signal })
  } catch (err) {
    // 用户取消优先判定：此时内部 controller 也被桥接 abort，不能再报「超时」。
    if (bridge.cancelled()) throw new RequestCancelledError()
    // 超时映射成 status 0：上层（vue-query 重试策略）据此识别「不会自己好」的失败并停止重试。
    if ((err as { name?: string } | null)?.name === 'AbortError') throw new ApiError('请求超时', 0)
    throw networkFailure(NETWORK_FAILURE_MESSAGE)
  } finally {
    clearTimeout(timeoutId)
    bridge.dispose()
  }

  if (!resp.ok) {
    if (resp.status === 401) {
      if (options?.requireAuth !== false && !options?.retried && !runtime.isRefreshRequest(path)) {
        try {
          await runtime.refreshSession()
        } catch (err) {
          throw runtime.authenticationFailed(err)
        }
        return requestWithRuntime<T>(runtime, method, path, { ...options, retried: true })
      }
      throw runtime.authenticationFailed(undefined, path)
    }
    if (resp.status === 403) {
      throw new PermissionError(FORBIDDEN_MESSAGE)
    }
    throw await errorEnvelopeError(resp.status, resp.statusText, resp)
  }

  if (options?.discardResponse || resp.status === 204) {
    return { success: true, data: undefined as T }
  }
  return parseJsonBody<ApiResponse<T>>(resp)
}
