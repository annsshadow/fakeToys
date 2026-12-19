// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/** 统一 API 响应结构（与 oa4rust ActionResult<T> 对齐） */
export interface ApiResponse<T = unknown> {
  success: boolean
  data: T
  message?: string
  code?: number
}

/** 分页响应 */
export interface PagedResponse<T> {
  data: T[]
  total: number
  page: number
  size: number
}

/**
 * 默认请求超时（R133）。与移动端 `uni.request` 的 30s 对齐：
 * 服务端/网络一直不响应时，前端不能无限等（否则列表永远停在 loading，表现为白屏）。
 * 上传接口仍按需显式传 `timeoutMs`：大文件上传不该被 30s 误杀。
 */
const DEFAULT_TIMEOUT_MS = 30_000


import {
  ApiError,
  AuthenticationError,
  FORBIDDEN_MESSAGE,
  LOGIN_FAILED_MESSAGE,
  NETWORK_FAILURE_MESSAGE,
  PermissionError,
  RequestCancelledError,
  SESSION_EXPIRED_MESSAGE,
  UPLOAD_FAILURE_MESSAGE,
  UPLOAD_TIMEOUT_MESSAGE,
  extractErrorMessage,
  httpStatusError,
  networkFailure,
} from './errors'

// 公开面保持不变：错误族仍从 `./api`（以及 `@oa4rust/core`）导出。
export * from './errors'

// U3：传输辅助（中止桥/响应解码）在 transport.ts，内部使用、不对外导出。
import { bridgeAbort, errorEnvelopeError, parseJsonBody } from './transport'
// U4：上传传输在 upload.ts，经 transportContext() 适配器取所需的三项。
import {
  upload,
  uploadBytes,
  uploadWithProgress,
  type TransportContext,
} from './upload'
// U5：流式读取在 stream.ts；命名与类方法同名，导入时加别名。
import { stream as streamTransport } from './stream'


/** 查询选项（传给 TanStack Query） */
export interface QueryOptions {
  enabled?: boolean
  staleTime?: number
  cacheTime?: number
  retry?: number | boolean
  retryDelay?: number | ((attempt: number) => number)
  meta?: Record<string, unknown>
}

/** mutation 选项 */
export interface MutationOptions<TData = unknown, TVariables = unknown> {
  onSuccess?: (data: TData, variables: TVariables, context: unknown) => void
  onError?: (error: unknown, variables: TVariables, context: unknown) => void
  onSettled?: (data: TData | undefined, error: unknown, variables: TVariables, context: unknown) => void
}

/**
 * 带自动认证头的 fetch 封装
 * 统一的请求封装，自动附带认证头
 */
export interface ApiRequestOptions {
  params?: Record<string, string>
  requireAuth?: boolean
  headers?: Record<string, string>
  /** 请求超时（毫秒）。普通请求默认 30s；`stream()` 里表示「空闲超时」（默认 60s，收到数据即重置）。 */
  timeoutMs?: number
  /** 成功时不读取响应体，用于可能包含遗留 token 字段的认证端点。 */
  discardResponse?: boolean
  /**
   * 调用方取消句柄（R143）。`abort()` 后请求/流会立刻断开，并以
   * `RequestCancelledError` 结束——这是「用户不再需要这个结果」，不是失败，
   * UI 不应提示错误。与内部超时（`ApiError('请求超时', 0)`）语义分开。
   */
  signal?: AbortSignal
}

export class ApiClient {
  private base: string
  private refreshPromise: Promise<void> | null = null
  private authenticationFailureHandler: (() => void) | null = null

  constructor(base = '') {
    this.base = base
  }

  /** 子路径部署时设置 API 前缀（如 '/oa4rust-api'），其后所有请求自动带上该前缀。 */
  setBase(base: string): void {
    this.base = base
  }

  setAuthenticationFailureHandler(handler: (() => void) | null): void {
    this.authenticationFailureHandler = handler
  }

  private resolveUrl(path: string): URL {
    if (/^https?:\/\//i.test(path)) return new URL(path)

    const base = this.base.replace(/\/+$/, '')
    let endpoint = path.startsWith('/') ? path : `/${path}`
    return new URL(`${base}${endpoint}`, window.location.origin)
  }

  private isRefreshRequest(path: string): boolean {
    return path === '/authentication/refresh'
  }

  async refreshSession(): Promise<void> {
    if (!this.refreshPromise) {
      this.refreshPromise = this.request<never>('POST', '/authentication/refresh', {
        body: null,
        requireAuth: false,
        discardResponse: true,
      })
        .then(() => undefined)
        .finally(() => {
          this.refreshPromise = null
        })
    }
    return this.refreshPromise
  }

  /**
   * 认证失败的唯一出口。
   *
   * `refreshSession()` 内部走的是 `request()`，refresh 本身 401 时已经调用过
   * 本方法并抛出了 `AuthenticationError`。外层 catch 若再调一次，同一次失败
   * 会通知上层两次（handler 弹 toast 就会弹两条）。传入 `cause` 后，已经通知
   * 过的错误原样透传，只有「refresh 因非认证原因失败」才补一次通知。
   */
  private authenticationFailed(cause?: unknown, path?: string): AuthenticationError {
    if (cause instanceof AuthenticationError) return cause
    this.authenticationFailureHandler?.()
    // 登录接口的 401 是凭据错误，不是会话过期（用户还没登录，无所谓会话失效）。
    const message = path && this.isLoginRequest(path) ? LOGIN_FAILED_MESSAGE : SESSION_EXPIRED_MESSAGE
    return new AuthenticationError(message)
  }

  /** 登录/认证类端点：这些接口的 401 表示凭据无效，而非已登录会话过期。 */
  private isLoginRequest(path: string): boolean {
    return (
      path === '/authentication/login' ||
      path === '/authentication' ||
      path === '/authentication/captcha' ||
      path.startsWith('/authentication/two')
    )
  }

  private async request<T>(
    method: string,
    path: string,
    options?: ApiRequestOptions & { body?: unknown; retried?: boolean },
  ): Promise<ApiResponse<T>> {
    const url = this.resolveUrl(path)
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
      credentials: 'include',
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
        if (options?.requireAuth !== false && !options?.retried && !this.isRefreshRequest(path)) {
          try {
            await this.refreshSession()
          } catch (err) {
            throw this.authenticationFailed(err)
          }
          return this.request<T>(method, path, { ...options, retried: true })
        }
        throw this.authenticationFailed(undefined, path)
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

  get<T>(path: string, options?: ApiRequestOptions): Promise<ApiResponse<T>> {
    return this.request<T>('GET', path, options)
  }

  post<T>(path: string, body?: unknown, options?: ApiRequestOptions): Promise<ApiResponse<T>> {
    return this.request<T>('POST', path, { ...options, body })
  }

  put<T>(path: string, body?: unknown, options?: ApiRequestOptions): Promise<ApiResponse<T>> {
    return this.request<T>('PUT', path, { ...options, body })
  }

  delete<T>(path: string, options?: ApiRequestOptions): Promise<ApiResponse<T>> {
    return this.request<T>('DELETE', path, options)
  }

  /** 文件上传（multipart/form-data） */
  async upload<T>(
    path: string,
    formData: FormData,
    options?: ApiRequestOptions & { timeoutMs?: number; method?: 'POST' | 'PUT' },
    retried = false,
  ): Promise<ApiResponse<T>> {
    return upload(this.transportContext(), path, formData, options, retried)
  }

  /** 文件上传（带真实进度回调；fetch 拿不到上传字节流，走 XHR）。 */
  uploadWithProgress<T>(
    path: string,
    formData: FormData,
    onProgress?: (percent: number) => void,
    options?: ApiRequestOptions & { timeoutMs?: number },
  ): Promise<ApiResponse<T>> {
    return uploadWithProgress(this.transportContext(), path, formData, onProgress, options)
  }

  async uploadBytes<T>(
    path: string,
    bytes: Blob | ArrayBuffer | Uint8Array,
    options?: ApiRequestOptions & { timeoutMs?: number; fileName?: string },
    retried = false,
  ): Promise<ApiResponse<T>> {
    return uploadBytes(this.transportContext(), path, bytes, options, retried)
  }

  /**
   * 上传/传输函数需要的最小上下文（C10 U4）。
   *
   * 用适配器而不是把 resolveUrl / refreshSession / authenticationFailed 改成 public：
   * 那会扩大 ApiClient 的公开 API，而本轮的约束是导出面零变化。
   */
  private transportContext(): TransportContext {
    return {
      resolveUrl: (path) => this.resolveUrl(path),
      refreshSession: () => this.refreshSession(),
      authenticationFailed: (cause, path) => this.authenticationFailed(cause, path),
    }
  }

  /**
   * SSE 流式 POST（实现见 stream.ts 的 `stream`）。
   * 401 刷新语义、R134 空闲超时（`options.timeoutMs` 表示「多久没有字节」）都不变。
   */
  async stream(
    path: string,
    body: unknown,
    onEvent: (event: string, data: string) => void,
    options?: ApiRequestOptions,
    retried = false,
  ): Promise<void> {
    return streamTransport(this.transportContext(), path, body, onEvent, options, retried)
  }

}


export const api = new ApiClient()
