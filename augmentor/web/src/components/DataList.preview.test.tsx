// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DataList 预览失败不得留旧结果（t413，来自 t411 盘点候选 1）
 *
 * 改前切数据集后预览请求失败：catch 只弹一条转瞬 toast，Table 仍显示上一个文件
 * 的行、「共 N 条」也不变 ⇒ 旧预览挂在新文件名下，用户分不清是失败还是没刷新。
 * 这里钉住：加载一开始就清旧行/旧条数、失败给持久错误行 + 重试、重试成功恢复。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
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
  spies.loadData = vi.fn().mockResolvedValue({ items: [], total: 0 })
  return { ...actual, getDataFiles: spies.getDataFiles, loadData: spies.loadData }
})

import DataList from './DataList'

beforeEach(() => {
  spies.getDataFiles.mockResolvedValue({ files: [] })
  spies.loadData.mockResolvedValue({ items: [], total: 0 })
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('DataList 预览失败不得留旧结果（t413）', () => {
  it('① 切数据集后预览失败：旧行与旧条数清空、持久错误可见；重试成功恢复', async () => {
    spies.loadData.mockResolvedValueOnce({
      items: [{ instruction: 'A 的问题', output: 'A 的回答' }],
      total: 2,
    })
    const { rerender } = render(<DataList value="a.json" />)
    expect(await screen.findByText('A 的问题')).toBeInTheDocument()
    expect(screen.getByText('共 2 条')).toBeInTheDocument()

    spies.loadData.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'preview boom' } },
    })
    rerender(<DataList value="b.json" />)

    // 修前：只有 toast，表格还是 A 的行、「共 2 条」也不变
    expect(await screen.findByText('加载数据预览失败')).toBeInTheDocument()
    expect(screen.getByText('preview boom')).toBeInTheDocument()
    expect(screen.queryByText('A 的问题')).not.toBeInTheDocument()
    expect(screen.getByText('共 0 条')).toBeInTheDocument()

    spies.loadData.mockResolvedValueOnce({
      items: [{ instruction: 'B 的问题', output: 'B 的回答' }],
      total: 1,
    })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    expect(await screen.findByText('B 的问题')).toBeInTheDocument()
    expect(screen.getByText('共 1 条')).toBeInTheDocument()
    expect(screen.queryByText('加载数据预览失败')).not.toBeInTheDocument()
  })

  it('② 切换数据集加载中就不再显示上一个文件的行（不拿旧行当过场）', async () => {
    spies.loadData.mockResolvedValueOnce({
      items: [{ instruction: 'A 的问题', output: 'A 的回答' }],
      total: 1,
    })
    const { rerender } = render(<DataList value="a.json" />)
    expect(await screen.findByText('A 的问题')).toBeInTheDocument()

    let resolveB!: (value: unknown) => void
    spies.loadData.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveB = resolve
      }),
    )
    rerender(<DataList value="b.json" />)
    // 修前：B 还在加载时 A 的行一直挂着，切文件后的过场里都是旧数据
    await waitFor(() => expect(screen.queryByText('A 的问题')).not.toBeInTheDocument())
    resolveB({ items: [{ instruction: 'B 的问题', output: 'B 的回答' }], total: 1 })
    expect(await screen.findByText('B 的问题')).toBeInTheDocument()
  })
})
