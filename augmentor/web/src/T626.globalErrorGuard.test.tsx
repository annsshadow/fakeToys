// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * T626：全局未处理异常 / 异步 rejection 兜底（错误可见性，不是 a11y）
 *
 * 缺陷：main.tsx 入口既无 window 'unhandledrejection' 也无 'error' 监听，
 * 任何漏出业务层 catch 的 Promise rejection / 同步异常都会静默消失 —— 用户点了
 * 没反应、界面停在旧状态，且控制台无痕。t621 的 ErrorBoundary 只覆盖渲染期同步
 * 错误，接不住异步 rejection；本模块补上异步期这道最后防线。
 *
 * 本文件把兜底行为锁成可证伪断言：
 *  ① unhandledrejection → 用户可见提示一次 + 控制台保留原始错误对象；
 *  ② 同一错误在时间窗内去重（不刷屏）；
 *  ③ 时间窗外同一错误可再次提示（窗口可恢复）；
 *  ④ error 事件（同步异常冒泡到 window）同样兜住；
 *  ⑤ uninstall 后不再拦截（可测试、不污染其它用例）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { installGlobalErrorGuard, type ErrorGuardOptions } from './globalErrorGuard'

const dispatchRejection = (reason: unknown) => {
  const event = new Event('unhandledrejection') as Event & { reason: unknown }
  Object.defineProperty(event, 'reason', { value: reason })
  window.dispatchEvent(event)
}

const dispatchError = (error: Error) => {
  const event = new Event('error') as Event & { error: Error; message: string }
  Object.defineProperty(event, 'error', { value: error })
  Object.defineProperty(event, 'message', { value: error.message })
  window.dispatchEvent(event)
}

describe('T626 全局错误兜底', () => {
  let uninstall: (() => void) | null = null
  let notify: ReturnType<typeof vi.fn<(text: string) => void>>
  let log: ReturnType<typeof vi.fn<(...args: unknown[]) => void>>
  let clock: number

  beforeEach(() => {
    clock = 0
    notify = vi.fn<(text: string) => void>()
    log = vi.fn<(...args: unknown[]) => void>()
    const options: ErrorGuardOptions = { notify, log, now: () => clock }
    uninstall = installGlobalErrorGuard(options)
  })

  afterEach(() => {
    uninstall?.()
    uninstall = null
    vi.restoreAllMocks()
  })

  it('① unhandledrejection → 提示一次且控制台保留原始错误', () => {
    dispatchRejection(new Error('boom'))
    expect(notify).toHaveBeenCalledTimes(1)
    expect(log).toHaveBeenCalledWith(
      expect.stringContaining('unhandledrejection'),
      expect.any(Error),
    )
  })

  it('② 同一错误在时间窗内去重（不刷屏）', () => {
    dispatchRejection('same failure')
    dispatchRejection('same failure')
    expect(notify).toHaveBeenCalledTimes(1)
  })

  it('③ 时间窗外同一错误可再次提示（窗口可恢复）', () => {
    dispatchRejection('same failure')
    expect(notify).toHaveBeenCalledTimes(1)
    clock = 3001
    dispatchRejection('same failure')
    expect(notify).toHaveBeenCalledTimes(2)
  })

  it('④ error 事件（同步异常冒泡到 window）同样兜住', () => {
    dispatchError(new Error('render boom'))
    expect(notify).toHaveBeenCalledTimes(1)
    expect(log).toHaveBeenCalledWith(expect.stringContaining('error'), expect.any(Error))
  })

  it('⑤ uninstall 后不再拦截（可测试、不污染其它用例）', () => {
    uninstall?.()
    uninstall = null
    dispatchRejection('after uninstall')
    expect(notify).not.toHaveBeenCalled()
  })
})
