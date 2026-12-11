// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, describe, expect, it, vi } from 'vitest'
import {
  isNetworkError,
  NETWORK_OFFLINE_TEXT,
  networkOffline,
  OFFLINE_FAILURE_THRESHOLD,
  setNetworkOnline,
  shouldMarkOffline,
  watchNetworkStatus,
} from './networkStatus'

afterEach(() => {
  setNetworkOnline(true)
  vi.restoreAllMocks()
})

describe('网络状态可见化（R144）', () => {
  it('系统上报 none 立即点亮，恢复 wifi 立即熄灭，清理函数解绑监听', () => {
    const listeners: Array<(res: { isConnected: boolean; networkType: string }) => void> = []
    const off = vi.fn()
    const stop = watchNetworkStatus({
      getNetworkType: ({ success }) => success?.({ networkType: 'none' }),
      onNetworkStatusChange: (listener) => listeners.push(listener),
      offNetworkStatusChange: off,
    })

    expect(networkOffline.value).toBe(true)
    expect(NETWORK_OFFLINE_TEXT).toContain('网络已断开')

    listeners[0]({ isConnected: true, networkType: 'wifi' })
    expect(networkOffline.value).toBe(false)
    listeners[0]({ isConnected: false, networkType: 'none' })
    expect(networkOffline.value).toBe(true)

    stop()
    expect(off).toHaveBeenCalledTimes(1)
  })

  it('平台缺 API 时不伪造「在线」，stop 也不抛', () => {
    setNetworkOnline(false)
    const stop = watchNetworkStatus({})
    expect(networkOffline.value).toBe(true)
    expect(() => stop()).not.toThrow()
  })

  it('连续失败阈值：1 次不点亮，2 次仅网络失败点亮，HTTP 500 不点亮', () => {
    const networkError = { status: 0, message: '网络连接失败' }
    expect(shouldMarkOffline(1, networkError)).toBe(false)
    expect(shouldMarkOffline(OFFLINE_FAILURE_THRESHOLD, networkError)).toBe(true)
    expect(shouldMarkOffline(5, { status: 500 })).toBe(false)
    expect(shouldMarkOffline(5, new Error('boom'))).toBe(false)

    expect(isNetworkError(networkError)).toBe(true)
    expect(isNetworkError({ status: 403 })).toBe(false)
    expect(isNetworkError(null)).toBe(false)
  })

})
