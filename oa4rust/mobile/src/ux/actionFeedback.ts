// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t5 移动端 UX：轻量操作反馈 + 连点节流。
 *
 * 移动端工程师保留 App.vue/index.vue 的改动权，本模块作为纯新增能力供按需接入：
 * - feedback.success/error 用 uni.showToast 给出明确反馈；无 uni 环境静默降级（便于 node 测试）；
 * - onceAction 以 key 维度做 700ms 节流，避免用户连点造成重复建单 / 重复提交；
 * - 不吞异常：业务失败的文案由调用方通过 feedback.error 呈现。
 */

const DEFAULT_THROTTLE_MS = 700
const lastFire = new Map<string, number>()

type UniLike = {
  showToast?: (options: Record<string, unknown>) => void
}

function uniRuntime(): UniLike | undefined {
  if (typeof globalThis === 'undefined') return undefined
  return (globalThis as unknown as { uni?: UniLike }).uni
}

export const feedback = {
  success(message: string): void {
    uniRuntime()?.showToast?.({ title: message, icon: 'success', duration: 1800 })
  },
  error(message: string): void {
    uniRuntime()?.showToast?.({ title: message, icon: 'error', duration: 2500 })
  },
}

/** 同 key 的连续触发只在窗口外真正执行；返回是否放行。 */
export function onceAction(key: string, now = Date.now(), windowMs = DEFAULT_THROTTLE_MS): boolean {
  const last = lastFire.get(key)
  if (last !== undefined && now - last < windowMs) return false
  lastFire.set(key, now)
  return true
}

/** 测试 / 重置用：清空节流表。 */
export function clearActionThrottle(): void {
  lastFire.clear()
}

export { DEFAULT_THROTTLE_MS }
