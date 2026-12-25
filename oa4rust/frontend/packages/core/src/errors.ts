// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 错误族（C10 U2）：API 错误类型、文案常量与错误解码工具。
 *
 * 从 api.ts 拆出：它们不依赖 ApiClient，也不 import 任何框架，可以单独阅读与测试。
 * api.ts 仍 `export * from './errors'`，因此对外路径
 * （`./api`、`@oa4rust/core`、`@oa4rust/sdk/core`）与符号名完全不变。
 */

/**
 * R138：后端安全修复后，写端点会把「无权限 / 目标已不存在」明确成 403/404。
 * 这两类不是异常网络状态，而是用户需要理解并据此行动的业务结果，因此给中文可读文案；
 * 其它状态码保留 `HTTP xxx` 形状，避免影响既有调用方的错误判定。
 */
export const FORBIDDEN_MESSAGE = '没有权限执行该操作'
export const NOT_FOUND_MESSAGE = '请求的资源不存在或已被删除'

/**
 * BUG-B：认证失败（401）有两类完全不同的语义，不能共用一条文案：
 *   - 登录接口的 401 = 凭据校验失败（用户名/密码错误或账户锁定）。用户仍在登录页，
 *     没有会话可「过期」，提示必须以凭据错误为导向，否则会误导用户去刷新会话。
 *   - 其它业务请求的 401 = 会话/令牌失效，需要重新登录。
 * 后端登录失败现为 HTTP 200 + ActionResult 错误信封（type:'error' + message，防枚举），
 * 由 SDK 读信封后抛 AuthenticationError；历史版本的 401 也仍是凭据错误。登录请求
 * requireAuth:false 不会触发 refresh，所以这里的认证失败永远不是「会话过期」。
 */
export const LOGIN_FAILED_MESSAGE = '用户名或密码错误，请重新输入'
export const SESSION_EXPIRED_MESSAGE = 'Session expired, please login again'

/**
 * R155 / B1：传输层网络失败文案归一化。
 * fetch/XHR 的底层错误是英文技术串（Failed to fetch / Network error / Timeout /
 * Request aborted），直接透到页面会变成「加载失败：Failed to fetch」。
 * 与移动 services/http.ts（R136）同口径，在这里换成中文可读文案；
 * status 保持 0，使 shouldRetryQuery 的不重试判定不变。
 */
export const NETWORK_FAILURE_MESSAGE = '网络连接失败，请检查网络后重试'
export const UPLOAD_FAILURE_MESSAGE = '上传失败，请检查网络后重试'
export const UPLOAD_TIMEOUT_MESSAGE = '上传超时，请检查网络后重试'

/** fetch/XHR 网络失败 → 归一化的 ApiError(status 0)。 */
export function networkFailure(message: string): ApiError {
  return new ApiError(message, 0)
}

export function httpStatusError(status: number, statusText?: string): ApiError {
  if (status === 404) return new ApiError(NOT_FOUND_MESSAGE, 404)
  return new ApiError(statusText ? `HTTP ${status}: ${statusText}` : `HTTP ${status}`, status)
}

/**
 * S0：后端 ActionResult 错误信封（type='error'、无 data）的真实原因提取。
 * message 为业务原因，prompt 为异常类名；成功信封或非信封返回空串，避免误判为错误。
 */
export function extractErrorMessage(payload: unknown): string {
  if (!payload || typeof payload !== 'object') return ''
  const envelope = payload as { type?: unknown; message?: unknown; prompt?: unknown }
  if (envelope.type !== 'error') return ''
  if (typeof envelope.message === 'string' && envelope.message.trim()) return envelope.message
  if (typeof envelope.prompt === 'string' && envelope.prompt.trim()) return envelope.prompt
  return ''
}

export class ApiError extends Error {
  constructor(
    public message: string,
    public status: number,
    public payload?: unknown,
  ) {
    super(message)
    this.name = 'ApiError'
  }
}

export class AuthenticationError extends ApiError {
  constructor(message: string) {
    super(message, 401)
    this.name = 'AuthenticationError'
  }
}

export class PermissionError extends ApiError {
  constructor(message: string) {
    super(message, 403)
    this.name = 'PermissionError'
  }
}

/**
 * 调用方主动取消（R143）：切换会话、离开页面等。不是失败，UI 应静默返回，
 * 不要弹「请求失败」。`status` 沿用 0 与 `ApiError` 契约一致。
 */
export class RequestCancelledError extends ApiError {
  constructor(message = '请求已取消') {
    super(message, 0)
    this.name = 'RequestCancelledError'
  }
}

/** 判断是否为调用方取消；UI 用它决定「静默返回」而不是「展示错误」。 */
export function isRequestCancelled(error: unknown): boolean {
  if (error instanceof RequestCancelledError) return true
  return (error as { name?: string } | null | undefined)?.name === 'RequestCancelledError'
}
