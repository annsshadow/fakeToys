// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * `request()` 的三段纯策略（C10 U7）：超时武装、失败归一化、401 刷新判定。
 *
 * 从 request.ts 拆出：这三段不依赖 `RequestRuntime`、也不持有状态，是纯函数，
 * 可以单独阅读与测试。request.ts 仍负责编排（URL/头/体 → fetch → 解码），
 * 公开面不变（本模块与 request.ts 都不经 index.ts 导出）。
 *
 * 行为与拆分前逐条相同，包括异常类型：
 * - `AbortError`（我们自己的超时看门狗）→ `ApiError('请求超时', 0)`；
 * - 调用方取消 → `RequestCancelledError`（**优先于**超时判定）；
 * - 其余传输层失败 → `networkFailure(NETWORK_FAILURE_MESSAGE)`。
 */

import {
  ApiError,
  NETWORK_FAILURE_MESSAGE,
  RequestCancelledError,
  networkFailure,
} from './errors'

/**
 * 默认请求超时（R133）。与移动端 `uni.request` 的 30s 对齐：
 * 服务端/网络一直不响应时，前端不能无限等（否则列表永远停在 loading，表现为白屏）。
 * 上传接口仍按需显式传 `timeoutMs`：大文件上传不该被 30s 误杀。
 */
export const DEFAULT_TIMEOUT_MS = 30_000

/**
 * 武装超时看门狗，返回清理函数。
 *
 * 到期只 abort 内部 controller（调用方的 signal 不受影响）。
 */
export function armRequestTimeout(
  controller: AbortController,
  timeoutMs?: number,
): () => void {
  const timeoutId = setTimeout(() => controller.abort(), timeoutMs ?? DEFAULT_TIMEOUT_MS)
  return () => clearTimeout(timeoutId)
}

/**
 * fetch 失败 → 归一化错误。
 *
 * `cancelled` 来自中止桥：用户取消时内部 controller 也被 abort，必须先判取消，
 * 否则会被误报成「请求超时」。
 */
export function normalizeFetchFailure(err: unknown, cancelled: boolean): ApiError {
  // 用户取消优先判定：此时内部 controller 也被桥接 abort，不能再报「超时」。
  if (cancelled) return new RequestCancelledError()
  // 超时映射成 status 0：上层（vue-query 重试策略）据此识别「不会自己好」的失败并停止重试。
  if ((err as { name?: string } | null)?.name === 'AbortError') {
    return new ApiError('请求超时', 0)
  }
  return networkFailure(NETWORK_FAILURE_MESSAGE)
}

/**
 * 401 时是否「先刷新会话再重放一次」。
 *
 * 四个条件缺一不可：有会话语义（requireAuth 不为 false）、还没重放过、
 * 不是刷新端点自身（否则无限递归）。
 */
export function shouldRefreshSession(
  requireAuth: boolean | undefined,
  retried: boolean | undefined,
  isRefreshRequest: boolean,
): boolean {
  return requireAuth !== false && !retried && !isRefreshRequest
}
