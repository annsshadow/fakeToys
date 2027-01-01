// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 移动端统一 API 传输层。
 *
 * 与桌面端 @oa4rust/sdk 的 ApiClient 语义对齐（401 自动 refresh、403 权限、统一错误类、
 * ApiResponse 结构），但底层使用 uni.request 以跨 H5 / App / 小程序多平台运行。
 * 认证模型与 oa4rust 后端一致：H5 目标携带同源 Cookie（withCredentials）；
 * 原生 / 小程序目标需经 setApiBase 指向后端绝对地址。
 */

import { extractErrorMessage, type ApiResponse } from '@oa4rust/core'

export interface MobileRequestOptions {
  params?: Record<string, string>
  /** 设为 false 可跳过 401 时的自动 refresh（登录 / 刷新 / who 等端点）。 */
  requireAuth?: boolean
  headers?: Record<string, string>
  /** 请求超时（毫秒）。默认 30000。 */
  timeoutMs?: number
  /** 成功时不解析响应体（可能包含遗留 token 字段的认证端点）。 */
  discardResponse?: boolean
}

export class ApiError extends Error {
  readonly status: number
  constructor(message: string, status: number, public payload?: unknown) {
    super(message)
    this.name = 'ApiError'
    this.status = status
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
 * R138：后端安全修复后 403/404 是写端点的正常业务结果（无权限 / 目标已不存在），
 * 文案必须可读；其它状态码保留 `HTTP xxx` 形状，避免影响页面既有错误判定。
 */
const FORBIDDEN_MESSAGE = '没有权限执行该操作'
const NOT_FOUND_MESSAGE = '请求的资源不存在或已被删除'

function httpStatusError(status: number): ApiError {
  return status === 404 ? new ApiError(NOT_FOUND_MESSAGE, 404) : new ApiError(`HTTP ${status}`, status)
}

/**
 * 2xx 响应体信封归一化：与桌面 ApiClient 同口径。
 * 网关误插 HTML 错误页 / 代理截断时 uni.request 的 res.data 会是非法 JSON 字符串，
 * 直接当 ApiResponse 返回会让页面把"服务端失败"误判为"成功但无结果"。
 * H5 上 res.data 是已解析对象、原生端可能是 JSON 文本，两种都接受；
 * undefined / null（no-content 简写）原样保留，不破坏既有空体语义。
 */
function parseEnvelope<T>(data: unknown, status: number): ApiResponse<T> {
  let value = data
  if (typeof value === 'string') {
    try {
      value = JSON.parse(value)
    } catch {
      throw new ApiError('malformed JSON response', status)
    }
  }
  // S0：2xx + type=error 是后端业务失败信封，必须拦截并携带真实业务原因；
  // 成功信封原样透传，页面 loadList 直接 role=alert 展示 err.message。
  const failure = extractErrorMessage(value)
  if (failure) throw new ApiError(failure, status, value)
  return value as ApiResponse<T>
}

let apiBase = ''
let authFailureHandler: (() => void) | null = null
let refreshPromise: Promise<void> | null = null

/** 设置后端绝对地址（原生 App / 小程序目标）。H5 目标走同源代理，保持默认空串即可。 */
export function setApiBase(base: string): void {
  apiBase = base.replace(/\/+$/, '')
  // 安全审计（2026-10）：明文 http:// 绝对地址会在生产环境传输登录凭据/会话 cookie。
  // 仅允许 localhost/127.0.0.1 形式的 dev 地址走 http；其余一律告警提示改用 https。
  if (apiBase.startsWith('http://') && !/^http:\/\/(localhost|127\.0\.0\.1)(:|$)/.test(apiBase)) {
    console.warn(
      '[oa4rust-mobile] insecure http:// API base detected:',
      apiBase,
      '— use https:// in production to protect credentials and session cookies',
    )
  }
}

export function getApiBase(): string {
  return apiBase
}

/** 认证失败（refresh 后仍 401）回调，会话存储据此清除本地用户。 */
export function setAuthenticationFailureHandler(handler: (() => void) | null): void {
  authFailureHandler = handler
}

function buildUrl(path: string, params?: Record<string, string>): string {
  const endpoint = path.startsWith('/') ? path : `/${path}`
  const url = apiBase ? `${apiBase}${endpoint}` : endpoint
  if (!params) return url
  const entries = Object.entries(params).filter(([, v]) => v !== undefined && v !== null)
  if (entries.length === 0) return url
  const qs = entries.map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(String(v))}`).join('&')
  return url + (url.includes('?') ? '&' : '?') + qs
}

function isRefreshRequest(path: string): boolean {
  return path === '/authentication/refresh'
}

/**
 * 网络失败文案归一化（R136）。uni.request / uni.uploadFile 的 `errMsg` 是平台英文串
 *（实测形态如 `request:fail timeout`），旧实现直接塞进 `ApiError.message`，
 * 页面再拼成「加载失败：request:fail timeout」给用户看。传输层是唯一出口，在这里归一化。
 */
function transportFailureMessage(raw: string | undefined, timeoutMessage: string, fallbackMessage: string): string {
  return raw && /timeout/i.test(raw) ? timeoutMessage : fallbackMessage
}

/**
 * 认证失败的唯一出口。
 *
 * - cause 已是 AuthenticationError 说明同一次失败已通知过（refreshSession 统一
 *   规范化共享 refreshPromise 的失败），直接透传，避免并发等待者重复清用户/弹窗。
 * - notify=false 用于 requireAuth:false 的登录/验证码等请求：401 是业务失败，
 *   不是会话过期，不得触发全局会话清理。
 * - detail 为 401 响应体中的业务 message（如密码错误/账号锁定），优先于回退文案。
 */
function authenticationFailed(cause?: unknown, detail = '', notify = true): AuthenticationError {
  if (cause instanceof AuthenticationError) return cause
  if (notify) authFailureHandler?.()
  return new AuthenticationError(detail || 'Session expired, please login again')
}

async function refreshSession(): Promise<void> {
  if (!refreshPromise) {
    refreshPromise = performRequest<never>('POST', '/authentication/refresh', null, {
      requireAuth: false,
      discardResponse: true,
    })
      .then(() => undefined)
      .catch((err) => {
        // 共享 refreshPromise 只在此处通知一次；所有等待者拿到同一个 AuthenticationError，
        // 经由上面的 cause 去重，不会再各自触发 authFailureHandler。
        throw authenticationFailed(err)
      })
      .finally(() => {
        refreshPromise = null
      })
  }
  return refreshPromise
}

type HttpMethod = 'GET' | 'POST' | 'PUT' | 'DELETE'

function performRequest<T>(
  method: HttpMethod,
  path: string,
  body: unknown,
  options: MobileRequestOptions & { retried?: boolean },
): Promise<ApiResponse<T>> {
  return new Promise((resolve, reject) => {
    const url = buildUrl(path, options.params)
    const header: Record<string, string> = {
      'Content-Type': 'application/json',
      ...options.headers,
    }

    const reqOptions = {
      url,
      method,
      data: method !== 'GET' && body !== null && body !== undefined ? body : undefined,
      header,
      timeout: options.timeoutMs ?? 30000,
      withCredentials: true,
    } as UniApp.RequestOptions

    uni.request({
      ...reqOptions,
      success: (res: UniApp.RequestSuccessCallbackResult) => {
        const status = res.statusCode
        const data = res.data as ApiResponse<T> | unknown
        if (status >= 200 && status < 300) {
          if (options.discardResponse || status === 204) {
            resolve({ success: true, data: undefined as T })
            return
          }
          // uni.request 的 success 是原生异步回调：parseEnvelope 抛出的 ApiError 若在
          // 回调内逃逸，外层 Promise 永远不会有 rejection。统一转 reject。
          try {
            resolve(parseEnvelope<T>(data, status))
          } catch (err) {
            reject(err)
          }
          return
        }
        if (status === 401) {
          const detail = extractErrorMessage(data)
          const notify = options.requireAuth !== false || isRefreshRequest(path)
          if (options.requireAuth !== false && !options.retried && !isRefreshRequest(path)) {
            refreshSession()
              .then(() => performRequest<T>(method, path, body, { ...options, retried: true }).then(resolve, reject))
              .catch((err) => reject(authenticationFailed(err, detail, notify)))
            return
          }
          reject(authenticationFailed(undefined, detail, notify))
          return
        }
        if (status === 403) {
          reject(new PermissionError(FORBIDDEN_MESSAGE))
          return
        }
        reject(httpStatusError(status))
      },
      fail: (err: UniApp.GeneralCallbackResult) => {
        reject(
          new ApiError(
            transportFailureMessage(err.errMsg, '请求超时，请检查网络后重试', '网络连接失败，请检查网络后重试'),
            0,
          ),
        )
      },
    })
  })
}

/** 文件上传（multipart）。移动端经 uni.uploadFile；filePath 为本地文件路径。 */
function performUpload<T>(
  path: string,
  filePath: string,
  options: MobileRequestOptions & { name?: string; formData?: Record<string, unknown> },
  retried = false,
): Promise<ApiResponse<T>> {
  return new Promise((resolve, reject) => {
    const url = buildUrl(path, options.params)
    uni.uploadFile({
      url,
      filePath,
      name: options.name ?? 'file',
      formData: options.formData as Record<string, string> | undefined,
      header: { ...options.headers },
      success: (res: UniApp.UploadFileSuccessCallbackResult) => {
        const status = res.statusCode
        const data: unknown = res.data
        if (status >= 200 && status < 300) {
          // 与普通请求共用 parseEnvelope：2xx type:error / 畸形 JSON 一律 reject ApiError。
          try {
            resolve(parseEnvelope<T>(data, status))
          } catch (err) {
            reject(err)
          }
          return
        }
        if (status === 401) {
          const detail = extractErrorMessage(data)
          const notify = options.requireAuth !== false
          if (options.requireAuth !== false && !retried) {
            refreshSession()
              .then(() => performUpload<T>(path, filePath, options, true).then(resolve, reject))
              .catch((err) => reject(authenticationFailed(err, detail, notify)))
            return
          }
          reject(authenticationFailed(undefined, detail, notify))
          return
        }
        if (status === 403) {
          reject(new PermissionError(FORBIDDEN_MESSAGE))
          return
        }
        reject(httpStatusError(status))
      },
      fail: (err: UniApp.GeneralCallbackResult) => {
        reject(
          new ApiError(
            transportFailureMessage(err.errMsg, '上传超时，请检查网络后重试', '上传失败，请检查网络后重试'),
            0,
          ),
        )
      },
    })
  })
}

export interface MobileApiClient {
  get: <T>(path: string, options?: MobileRequestOptions) => Promise<ApiResponse<T>>
  post: <T>(path: string, body?: unknown, options?: MobileRequestOptions) => Promise<ApiResponse<T>>
  put: <T>(path: string, body?: unknown, options?: MobileRequestOptions) => Promise<ApiResponse<T>>
  delete: <T>(path: string, options?: MobileRequestOptions) => Promise<ApiResponse<T>>
  /** DELETE 携带 JSON 体（后端 DELETE + Json<Value> 的团队写路由等）。 */
  deleteWithBody: <T>(path: string, body?: unknown, options?: MobileRequestOptions) => Promise<ApiResponse<T>>
  upload: <T>(
    path: string,
    filePath: string,
    options?: MobileRequestOptions & { name?: string; formData?: Record<string, unknown> },
  ) => Promise<ApiResponse<T>>
  refresh: () => Promise<void>
}

export const mapi: MobileApiClient = {
  get: <T>(path: string, options?: MobileRequestOptions) => performRequest<T>('GET', path, undefined, options ?? {}),
  post: <T>(path: string, body?: unknown, options?: MobileRequestOptions) =>
    performRequest<T>('POST', path, body, options ?? {}),
  put: <T>(path: string, body?: unknown, options?: MobileRequestOptions) =>
    performRequest<T>('PUT', path, body, options ?? {}),
  delete: <T>(path: string, options?: MobileRequestOptions) =>
    performRequest<T>('DELETE', path, undefined, options ?? {}),
  deleteWithBody: <T>(path: string, body?: unknown, options?: MobileRequestOptions) =>
    performRequest<T>('DELETE', path, body, options ?? {}),
  upload: <T>(
    path: string,
    filePath: string,
    options?: MobileRequestOptions & { name?: string; formData?: Record<string, unknown> },
  ) => performUpload<T>(path, filePath, options ?? {}),
  refresh: () => refreshSession(),
}
