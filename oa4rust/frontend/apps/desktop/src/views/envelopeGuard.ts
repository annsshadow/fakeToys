// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 视图层错误信封守卫（零 SDK 直接导入，兼容运行时仅 mock api 的契约测试）：
 * 门面已统一 guardEnvelope 抛 ApiError；这里仅拦截直接调用中残留的 2xx + type=error 信封，
 * 错误文案取后端真实 message/prompt，绝不改写为固定 HTTP 文案。
 */
function envelopeFailure(value: unknown): string {
  if (!value || typeof value !== 'object') return ''
  const payload = value as Record<string, unknown>
  if (String(payload.type ?? '') !== 'error') return ''
  return String(payload.message ?? payload.prompt ?? '请求失败')
}

export function requireSuccess<T>(response: T): T {
  const failure = envelopeFailure(response)
  if (failure) {
    const error = new Error(failure) as Error & { name: string; payload?: unknown }
    error.name = 'ApiError'
    error.payload = response
    throw error
  }
  return response
}

export function describeFailure(label: string, error: unknown): string {
  if (error instanceof Error && error.message) return label + '：' + error.message
  return label + '：服务端未确认'
}
