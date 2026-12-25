// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t241 A 模式共享钩子的守卫。
 *
 * 钉四件事：① 成功才推进 lastOkAt；② 刷新失败保留旧 data 并置 stale（页面据此明标「上次读数」）；
 * ③ 并发只有最后一发能落地（序号守卫，迟到的旧回执不许覆盖新结果）；
 * ④ autoLoad=false 时挂载不发请求，run 才发。
 */
import { describe, expect, it, vi } from 'vitest'
import { act, renderHook, waitFor } from '@testing-library/react'
import { useAsyncResource } from './useAsyncResource'

describe('useAsyncResource（t241 A 模式信封）', () => {
  it('成功：data 落地、error 清空、lastOkAt 推进、stale 为假', async () => {
    const loader = vi.fn().mockResolvedValue({ n: 1 })
    const { result } = renderHook(() => useAsyncResource(loader))
    expect(result.current.loading).toBe(true)
    await waitFor(() => expect(result.current.data).toEqual({ n: 1 }))
    expect(result.current.error).toBeNull()
    expect(result.current.stale).toBe(false)
    expect(result.current.lastOkAt).not.toBeNull()
  })

  it('刷新失败：保留旧 data、置 error 与 stale，lastOkAt 停在上次成功时刻', async () => {
    const loader = vi.fn().mockResolvedValueOnce({ n: 1 }).mockRejectedValueOnce(new Error('boom'))
    const { result } = renderHook(() => useAsyncResource(loader))
    await waitFor(() => expect(result.current.data).toEqual({ n: 1 }))
    const okAt = result.current.lastOkAt
    await act(async () => {
      await result.current.run()
    })
    expect(result.current.data).toEqual({ n: 1 })
    expect(result.current.error).toBeTruthy()
    expect(result.current.stale).toBe(true)
    expect(result.current.lastOkAt).toBe(okAt)
  })

  it('并发序号守卫：慢的旧请求后到，不许覆盖新的结果', async () => {
    let resolveSlow: (v: { n: number }) => void = () => {}
    const slow = new Promise<{ n: number }>((r) => {
      resolveSlow = r
    })
    const loader = vi.fn().mockReturnValueOnce(slow).mockResolvedValueOnce({ n: 2 })
    const { result } = renderHook(() =>
      useAsyncResource<{ n: number }>(loader, { autoLoad: false }),
    )
    let first: Promise<{ n: number } | null> = Promise.resolve(null)
    act(() => {
      first = result.current.run()
    })
    await act(async () => {
      await result.current.run()
    })
    expect(result.current.data).toEqual({ n: 2 })
    await act(async () => {
      resolveSlow({ n: 1 })
      await first
    })
    expect(result.current.data).toEqual({ n: 2 })
  })

  it('autoLoad=false：挂载不发请求，run 才发', async () => {
    const loader = vi.fn().mockResolvedValue({ n: 3 })
    const { result } = renderHook(() => useAsyncResource(loader, { autoLoad: false }))
    expect(loader).not.toHaveBeenCalled()
    expect(result.current.loading).toBe(false)
    await act(async () => {
      await result.current.run()
    })
    expect(loader).toHaveBeenCalledTimes(1)
    expect(result.current.data).toEqual({ n: 3 })
  })
})
