// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * useFileOptions 的三态契约（t235）
 *
 * 6 个页面曾各抄一份 `getDataFiles().then(setX).catch(toast)`，于是：
 * ① 首载失败时列表仍是 []，与「真的没有数据集」不可区分；
 * ② 真空列表没有任何去处指引；
 * ③ 挂起时既不该冒充空态、也不该提前报「失败」；
 * ④ 刷新失败不得把上一次成功拿到的列表清空（已选项会连带消失）。
 * 这里把四条约定逐条钉死，另外守住并发序号（先发后到的旧响应作废）。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, renderHook, waitFor } from '@testing-library/react'

const spies = vi.hoisted(() => ({
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi.fn()
  return { ...actual, getDataFiles: spies.getDataFiles }
})

import { useFileOptions } from './useFileOptions'

afterEach(() => {
  cleanup()
  vi.clearAllMocks()
})

const file = (name: string) => ({ name, size: 10, modified: 0 })

describe('useFileOptions 三态', () => {
  it('首载成功：files/names 落地，loading 收尾，error 为空', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [file('a.jsonl'), file('b.jsonl')] })

    const { result } = renderHook(() => useFileOptions())

    expect(result.current.loading).toBe(true) // 挂起从第一帧就是真，不闪空态
    await waitFor(() => expect(result.current.loading).toBe(false))
    expect(result.current.names).toEqual(['a.jsonl', 'b.jsonl'])
    expect(result.current.error).toBeNull()
  })

  it('① 首载失败：error 带后端 detail，而不是让 [] 冒充空态', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })

    const { result } = renderHook(() => useFileOptions())

    await waitFor(() => expect(result.current.error).toBe('registry unreadable'))
    expect(result.current.loading).toBe(false)
    expect(result.current.files).toEqual([])
  })

  it('③ 挂起：既不冒充空态（error 仍空），也不结束 loading', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))

    const { result } = renderHook(() => useFileOptions())

    expect(result.current.loading).toBe(true)
    expect(result.current.error).toBeNull()
    expect(result.current.files).toEqual([])
  })

  it('② 真空列表：loading 结束且 error 为空（与 ① 靠 error 区分）', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })

    const { result } = renderHook(() => useFileOptions())

    await waitFor(() => expect(result.current.loading).toBe(false))
    expect(result.current.files).toEqual([])
    expect(result.current.error).toBeNull()
  })

  it('④ 刷新失败：保留上一次成功的列表，只把 error 置上', async () => {
    spies.getDataFiles.mockResolvedValueOnce({ files: [file('keep.jsonl')] })
    spies.getDataFiles.mockRejectedValueOnce(new Error('boom'))

    const { result } = renderHook(() => useFileOptions())
    await waitFor(() => expect(result.current.names).toEqual(['keep.jsonl']))

    await result.current.reload()
    await waitFor(() => expect(result.current.error).toBeTruthy())
    expect(result.current.names).toEqual(['keep.jsonl'])
  })

  it('并发 reload 只有最后一发的响应能落地（先发后到的旧响应作废）', async () => {
    let resolveFirst: (v: {
      files: { name: string; size: number; modified: number }[]
    }) => void = () => {}
    spies.getDataFiles.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveFirst = resolve
        }),
    )
    spies.getDataFiles.mockResolvedValueOnce({ files: [file('newer.jsonl')] })

    const { result } = renderHook(() => useFileOptions({ autoLoad: false }))
    const first = result.current.reload()
    await result.current.reload()
    await waitFor(() => expect(result.current.names).toEqual(['newer.jsonl']))

    // 必须在 act 里放行旧请求并等它落地，再 waitFor 断言：
    // 否则状态更新还没冲刷，删掉序号守卫的变异体也能 8/8 绿（t252 复核发现）。
    await act(async () => {
      resolveFirst({ files: [file('older.jsonl')] })
      await first
    })
    await waitFor(() => expect(result.current.names).toEqual(['newer.jsonl']))
  })

  it('onLoaded 拿到整条记录（DataManagement 靠它维护默认选中）', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [file('x.jsonl')] })
    const onLoaded = vi.fn()

    renderHook(() => useFileOptions({ onLoaded }))

    await waitFor(() => expect(onLoaded).toHaveBeenCalledWith([file('x.jsonl')]))
  })

  it('autoLoad=false 时挂载不取数，手动 reload 才取', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })

    const { result } = renderHook(() => useFileOptions({ autoLoad: false }))
    expect(spies.getDataFiles).not.toHaveBeenCalled()
    expect(result.current.loading).toBe(false)

    await result.current.reload()
    expect(spies.getDataFiles).toHaveBeenCalledTimes(1)
  })
})
