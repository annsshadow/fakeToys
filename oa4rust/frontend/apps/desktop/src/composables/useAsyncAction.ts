// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t5 UX：异步操作的一次性执行 + 状态反馈。
 *
 * 真实痛点：管理页「保存 / 提交 / 删除」按钮在慢请求期间可被重复点击，产生重复建单；
 * 失败时只 console.error，用户以为没点上；成功后没有确认。本 composable 把
 * 「防重入 + 状态 + 文案反馈」收敛为一条路径：
 * - pending 期间再次 run 直接复用同一个在途 Promise（去重，不产生第二次请求）；
 * - 成功/失败均落到 status + error ref，并可选回调给 toast；
 * - run 不向调用方抛异常：错误写入 error ref 由 UI 呈现，返回 undefined。
 *
 * 纯函数 describeActionError 可独立测试；不依赖 DOM 与任何第三方包。
 */

import { type Ref, ref } from 'vue'

export type AsyncStatus = 'idle' | 'pending' | 'success' | 'error'

export interface AsyncActionFeedback {
  onSuccess?: (message: string) => void
  onError?: (message: string) => void
  successMessage?: string | ((result: unknown) => string)
  errorLabel?: string
}

export interface AsyncAction<R, A extends unknown[]> {
  status: Ref<AsyncStatus>
  pending: Ref<boolean>
  error: Ref<string>
  run: (...args: A) => Promise<R | undefined>
  reset: () => void
}

/** 非 Error 抛出也给出稳定非空文案，避免屏幕只剩一个空红条。 */
export function describeActionError(label: string, error: unknown): string {
  const raw = (error as { message?: unknown } | null | undefined)?.message
  const detail = typeof raw === 'string' && raw.trim() ? raw.trim() : '未知错误'
  return `${label}：${detail}`
}

export function useAsyncAction<R, A extends unknown[] = unknown[]>(
  action: (...args: A) => Promise<R>,
  feedback: AsyncActionFeedback = {},
): AsyncAction<R, A> {
  const status = ref<AsyncStatus>('idle')
  const error = ref('')
  const pending = ref(false)
  let inflight: Promise<R | undefined> | null = null

  // 不能声明为 async：async 会把返回值再包一层新 Promise，破坏「重复 run 复用同一个
  // 在途 Promise」的契约（调用方拿到的 identity 不同）。直接返回内部 task 即可。
  function run(...args: A): Promise<R | undefined> {
    if (inflight) return inflight
    status.value = 'pending'
    error.value = ''
    pending.value = true

    const task = (async () => {
      try {
        const result = await action(...args)
        status.value = 'success'
        const message =
          typeof feedback.successMessage === 'function'
            ? feedback.successMessage(result)
            : (feedback.successMessage ?? '操作成功')
        feedback.onSuccess?.(message)
        return result
      } catch (err) {
        const message = describeActionError(feedback.errorLabel ?? '操作失败', err)
        error.value = message
        status.value = 'error'
        feedback.onError?.(message)
        return undefined
      } finally {
        pending.value = false
        inflight = null
      }
    })()

    inflight = task
    return task
  }

  function reset(): void {
    status.value = 'idle'
    error.value = ''
    pending.value = false
    inflight = null
  }

  return { status, pending, error, run, reset }
}
