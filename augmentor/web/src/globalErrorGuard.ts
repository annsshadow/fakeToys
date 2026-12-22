// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 全局错误兜底（t626）：接住漏出业务层 catch 的异步 rejection 与同步异常。
 *
 * 背景：main.tsx 入口原本没有 window 'unhandledrejection' / 'error' 监听，
 * 任何未捕获的失败都会静默消失 —— 用户点了没反应、界面停在旧状态。
 * t621 的 ErrorBoundary 只覆盖渲染期同步错误，接不住异步 rejection；
 * 本模块补上异步期这道最后防线，与 ErrorBoundary 分工明确、互不重复。
 *
 * 设计：
 * - default notify 用 antd message（与全站错误提示同款），default log 用 console.error
 *   保留原始错误对象，便于排障；
 * - 时间窗去重（默认 3s）：同一错误连续失败只提示一次，避免刷屏；
 * - 依赖可注入（notify/log/now/dedupeMs）以便 RTL 精确断言，不引入新依赖；
 * - 返回 uninstall 函数，测试与 StrictMode 均可幂等卸载。
 */
import { message } from 'antd'

export interface ErrorGuardOptions {
  /** 用户可见提示通道，默认 antd message.error */
  notify?: (text: string) => void
  /** 原始错误日志通道，默认 console.error */
  log?: (...args: unknown[]) => void
  /** 单调时钟，测试可注入以便验证时间窗；默认 Date.now */
  now?: () => number
  /** 去重时间窗（毫秒），默认 3000 */
  dedupeMs?: number
}

const DEFAULT_DEDUPE_MS = 3000
const FALLBACK_NOTIFY = '操作失败，请稍后重试'

function reasonText(reason: unknown): string {
  if (reason instanceof Error) return reason.message
  if (typeof reason === 'string') return reason
  try {
    return JSON.stringify(reason)
  } catch {
    return String(reason)
  }
}

/**
 * 注册全局兜底监听，返回卸载函数。
 * 卸载后同一实例不再提示（测试间互不污染）。
 */
export function installGlobalErrorGuard(options: ErrorGuardOptions = {}): () => void {
  const notify = options.notify ?? ((text: string) => void message.error(text))
  const log = options.log ?? ((...args: unknown[]) => console.error(...args))
  const now = options.now ?? Date.now
  const dedupeMs = options.dedupeMs ?? DEFAULT_DEDUPE_MS

  let lastKey = ''
  let lastAt = -Infinity

  const report = (kind: 'unhandledrejection' | 'error', reason: unknown) => {
    // 原始错误始终进日志（含 Error 对象与堆栈），排障信息不丢。
    log(`[globalErrorGuard] ${kind}`, reason)
    const key = `${kind}:${reasonText(reason)}`
    const at = now()
    if (key === lastKey && at - lastAt < dedupeMs) return
    lastKey = key
    lastAt = at
    notify(FALLBACK_NOTIFY)
  }

  const onRejection = (event: PromiseRejectionEvent) => {
    report('unhandledrejection', event.reason)
  }
  const onError = (event: ErrorEvent) => {
    report('error', event.error ?? event.message)
  }

  window.addEventListener('unhandledrejection', onRejection)
  window.addEventListener('error', onError)

  return () => {
    window.removeEventListener('unhandledrejection', onRejection)
    window.removeEventListener('error', onError)
  }
}
