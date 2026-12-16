// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 切换文件时的页码（T116）
 *
 * 存在理由：文件下拉的 `onChange` 只改 `selectedFile`，页码留在原页。用户在第 3 页时
 * 切到的另一份文件如果只有一页，列表请求仍按第 3 页发，表格当场变空（「暂无数据」），
 * 必须手动点回第 1 页才看得到内容。切文件是换数据集，页码应当回到第 1 页。
 *
 * 证伪方式：a.json 的 total 足够多页，先点第 2 页；再切到 b.jsonl，断言最后一次
 * `loadData` 的第 2 参是 1。旧实现会是 2（红）。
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

const fx = vi.hoisted(() => ({
  spies: {
    getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
    loadData: null as unknown as ReturnType<typeof vi.fn>,
  },
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  fx.spies.loadData = vi.fn()
  return { ...actual, getDataFiles: fx.spies.getDataFiles, loadData: fx.spies.loadData }
})

import DataManagement from './DataManagement'

const { spies } = fx

beforeEach(() => {
  spies.loadData.mockReset()
  // a.json 有多页（total 45），b.jsonl 只有一页
  spies.loadData.mockImplementation((file: string) =>
    Promise.resolve({ items: [], indices: [], total: file === 'a.json' ? 45 : 1 }),
  )
})

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('DataManagement 切换文件', () => {
  it('切文件后页码回到第 1 页，而不是沿用上一份文件的页', async () => {
    const { container } = render(<DataManagement />)
    const select = container.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(select.value).toBe('a.json'), { timeout: 10000 })
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('a.json', 1, 20, ''))

    // 翻到第 2 页
    fireEvent.click(screen.getByRole('button', { name: 'Page 2' }))
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('a.json', 2, 20, ''))

    // 切到只有一页的 b.jsonl
    fireEvent.change(select, { target: { value: 'b.jsonl' } })
    await waitFor(() => expect(spies.loadData).toHaveBeenLastCalledWith('b.jsonl', 1, 20, ''))
  })
})
