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

import { AuthenticationError, FORBIDDEN_MESSAGE, PermissionError, extractErrorMessage } from './errors'
import { bridgeAbort, errorEnvelopeError, parseJsonBody } from './transport'
import { armRequestTimeout, normalizeFetchFailure, shouldRefreshSession } from './requestPolicy'
import { applyQueryParams, buildRequestInit } from './requestInit'
import type { ApiRequestOptions, ApiResponse } from './api'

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
  // U8：查询参数写入与 init 组装是纯函数，在 requestInit.ts。
  applyQueryParams(url, options?.params)
  const init = buildRequestInit(method, options, runtime.credentials)

  const controller = new AbortController()
  const bridge = bridgeAbort(options?.signal, controller)
  // U7：超时武装/清理在 requestPolicy.ts。
  const clearRequestTimeout = armRequestTimeout(controller, options?.timeoutMs)

  let resp: Response
  try {
    resp = await fetch(url.toString(), { ...init, signal: controller.signal })
  } catch (err) {
    // U7：失败归一化（取消优先于超时）在 requestPolicy.ts。
    throw normalizeFetchFailure(err, bridge.cancelled())
  } finally {
    clearRequestTimeout()
    bridge.dispose()
  }

  if (!resp.ok) {
    if (resp.status === 401) {
      // U7：刷新+重放一次的判定在 requestPolicy.ts。
      if (shouldRefreshSession(options?.requireAuth, options?.retried, runtime.isRefreshRequest(path))) {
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
      // t523：403 也读错误信封，保留服务端可展示的原因（如「work 已结束，不能退回」）。
      // 此前无条件用通用文案，把用户可行动的业务原因覆盖掉了；空 body / 非信封
      // 仍回退通用文案。类型与 status 不变（PermissionError / 403）。
      let detail = ''
      try {
        detail = extractErrorMessage(await resp.json())
      } catch {
        // 空 body 或非法 JSON：用通用文案
      }
      throw new PermissionError(detail || FORBIDDEN_MESSAGE)
    }
    throw await errorEnvelopeError(resp.status, resp.statusText, resp)
  }

  if (options?.discardResponse || resp.status === 204) {
    return { success: true, data: undefined as T }
  }
  return parseJsonBody<ApiResponse<T>>(resp)
}
