// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DataList 预览竞态（t39，t29 审计第 8 条）
 *
 * 修前：预览请求没有序号/取消，快速切换文件时先发后到的旧响应会覆盖新文件的预览
 * （用户看到 A 的内容挂在新文件名下）。修后：只采纳最后一次请求的结果。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'

window.matchMedia =
  window.matchMedia ||
  ((query: string) =>
    ({
      matches: false,
      media: query,
      onchange: null,
      addListener: () => {},
      removeListener: () => {},
      addEventListener: () => {},
      removeEventListener: () => {},
      dispatchEvent: () => false,
    }) as unknown as MediaQueryList)
class RO {
  observe() {}
  unobserve() {}
  disconnect() {}
}
window.ResizeObserver = window.ResizeObserver || (RO as unknown as typeof ResizeObserver)

const spies = vi.hoisted(() => ({
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  loadData: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [] })
  spies.loadData = vi.fn()
  return { ...actual, getDataFiles: spies.getDataFiles, loadData: spies.loadData }
})

import DataList from './DataList'

function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((r) => {
    resolve = r
  })
  return { promise, resolve }
}

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('DataList 预览竞态', () => {
  it('先发后到的旧预览不覆盖新文件的预览', async () => {
    const first = deferred<unknown>()
    const second = deferred<unknown>()
    spies.loadData.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise)

    const { rerender } = render(<DataList value="a.json" />)
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledTimes(1))

    // 切到另一个文件，第二次请求先回来
    rerender(<DataList value="b.json" />)
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledTimes(2))
    second.resolve({
      items: [{ instruction: 'B 的问题', output: 'B 的回答' }],
      total: 1,
    })
    expect(await screen.findByText('B 的问题')).toBeInTheDocument()

    // 第一次请求姗姗来迟：修前这里会把 B 的预览换成 A
    first.resolve({
      items: [{ instruction: 'A 的问题', output: 'A 的回答' }],
      total: 1,
    })
    await waitFor(() => expect(screen.queryByText('A 的问题')).not.toBeInTheDocument())
    expect(screen.getByText('B 的问题')).toBeInTheDocument()
  })
})
