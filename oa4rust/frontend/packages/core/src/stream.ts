// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 流式读取（C10 U5）：SSE 流式 POST 的传输与事件解析。
 *
 * 从 api.ts 拆出：只依赖 `TransportContext`（URL 解析 / 会话刷新 / 认证失败构造）
 * 与传输辅助（中止桥、错误信封），不持有 ApiClient 的私有状态。
 *
 * 类型依赖是 **type-only**（`import type`），编译后消失，因此与 api.ts 无运行时循环。
 */

import {
  ApiError,
  FORBIDDEN_MESSAGE,
  NETWORK_FAILURE_MESSAGE,
  PermissionError,
  RequestCancelledError,
  networkFailure,
} from './errors'
import { bridgeAbort, errorEnvelopeError } from './transport'
import type { TransportContext } from './upload'
import type { ApiRequestOptions } from './api'

/**
 * 流式响应默认空闲超时（R134）。SSE 是长连接，不能用「总时长」超时，
 * 但「连续一段时间一个字节都没收到」说明连接已死（半开 TCP / 代理掐断 /
 * 上游 LLM 不再吐数据），继续等只会让页面永远停在「生成中」。
 * 每收到一个分块重新计时；首字节之前同样生效（服务端连响应头都不发也算死连接）。
 * 后端 `chat_completion_stream` 未配置 SSE keep-alive，因此取一个宽于正常首字节延迟的值。
 */
const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 60_000

/**
 * SSE 流式 POST（POST + text/event-stream 响应）。
 * 每收到一个完整 SSE 事件回调 onEvent(event, data)；流结束 resolve。
 * 401 时的会话刷新语义与 request() 一致。
 *
 * R134：空闲超时。`options.timeoutMs` 在这里表示「多久没有任何字节就判定连接已死」
 * （默认 60s，收到分块即重置），超时以 `ApiError('流式响应超时', 0)` 结束，
 * 由调用方展示明确文案，而不是让 `await stream()` 永远不返回。
 */
export async function stream(
  ctx: TransportContext,
  path: string,
  body: unknown,
  onEvent: (event: string, data: string) => void,
  options?: ApiRequestOptions,
  retried = false,
): Promise<void> {
  const url = ctx.resolveUrl(path)
  const idleMs = options?.timeoutMs ?? DEFAULT_STREAM_IDLE_TIMEOUT_MS
  const controller = new AbortController()
  const bridge = bridgeAbort(options?.signal, controller)
  let idleTimer: ReturnType<typeof setTimeout> | null = null
  let idleTimedOut = false
  const clearIdle = () => {
    if (idleTimer) {
      clearTimeout(idleTimer)
      idleTimer = null
    }
  }
  const armIdle = () => {
    clearIdle()
    idleTimer = setTimeout(() => {
      idleTimedOut = true
      controller.abort()
    }, idleMs)
  }

  try {
    armIdle()
    const resp = await fetch(url.toString(), {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', ...options?.headers },
      credentials: 'include',
      body: JSON.stringify(body ?? {}),
      signal: controller.signal,
    })
    if (!resp.ok) {
      if (resp.status === 401 && options?.requireAuth !== false && !retried) {
        try {
          await ctx.refreshSession()
        } catch (err) {
          throw ctx.authenticationFailed(err)
        }
        return stream(ctx, path, body, onEvent, options, true)
      }
      if (resp.status === 401) throw ctx.authenticationFailed()
      if (resp.status === 403) throw new PermissionError(FORBIDDEN_MESSAGE)
      throw await errorEnvelopeError(resp.status, resp.statusText, resp)
    }
    if (!resp.body) throw new ApiError('no response body stream', resp.status)
    const reader = resp.body.getReader()
    const decoder = new TextDecoder()
    let buf = ''
    const emitEvent = (raw: string): void => {
      let event = 'message'
      const dataLines: string[] = []
      for (const line of raw.split(/\r?\n/)) {
        if (line.startsWith('event:')) event = line.slice(6).trim()
        else if (line.startsWith('data:')) dataLines.push(line.slice(5).trimStart())
      }
      if (dataLines.length) onEvent(event, dataLines.join('\n'))
    }
    // 解析所有以空行分隔的完整事件，返回未闭合的尾部缓冲。
    const drainEvents = (): string => {
      for (;;) {
        const m = buf.match(/(?:\r?\n){2}/)
        if (!m || m.index === undefined) return buf
        emitEvent(buf.slice(0, m.index))
        buf = buf.slice(m.index + m[0].length)
      }
    }
    for (;;) {
      const { done, value } = await reader.read()
      if (done) break
      armIdle()
      buf += decoder.decode(value, { stream: true })
      // SSE 事件以空行分隔（容忍 \r\n）
      drainEvents()
    }
    // 流结束时缓冲区可能还留着最后一条事件（服务端未补终止空行），
    // 且解码器内部可能还有未输出的多字节字符；flush 后一并处理，避免
    // 丢失结束事件 / 最后一段 token。
    buf = drainEvents()
    buf += decoder.decode()
    if (buf.trim()) emitEvent(buf)
  } catch (err) {
    // 用户取消优先：切换会话/离开页面时应静默结束，不报「流式响应超时」。
    if (bridge.cancelled()) throw new RequestCancelledError()
    // 只有「我们自己的空闲看门狗」超时才改写错误；其余（401/403/网络/解析）原样抛。
    if (idleTimedOut) throw new ApiError('流式响应超时', 0)
    // stream 的 try 块包住了状态判定：认证/权限/HTTP 状态/无 body 等语义错误
    // 都已是 ApiError（含子类），必须原样透传；这里只归一化传输层原始网络异常。
    if (err instanceof ApiError) throw err
    throw networkFailure(NETWORK_FAILURE_MESSAGE)
  } finally {
    clearIdle()
    bridge.dispose()
  }
}
