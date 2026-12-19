// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DataManagement 四格式导出并发（t497，t495 复核列出的同形残留）
 *
 * 缺陷形状：`exportingFormat` 是单个字符串，两种格式导出同时在飞时，先回来的那只
 * 在 finally 里 `setExportingFormat('')`，把另一格式的 loading 一起摘掉 ⇒ 按钮提前
 * 可点、可重复提交。四只按钮各自独立，没有 disabled 互斥，并发窗口真实存在。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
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
  exportData: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'train_data.json' }] })
  spies.loadData = vi.fn().mockResolvedValue({ items: [], total: 0 })
  spies.exportData = vi.fn()
  return {
    ...actual,
    getDataFiles: spies.getDataFiles,
    loadData: spies.loadData,
    exportData: spies.exportData,
  }
})

import DataManagement from './DataManagement'

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('DataManagement 四格式导出并发（忙态）', () => {
  it('两格式同时在飞：先回的那只不许清掉另一格式的 loading，也不许让它重复提交', async () => {
    let resolveJsonl!: (value: unknown) => void
    let resolveAlpaca!: (value: unknown) => void
    spies.exportData
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            resolveJsonl = resolve
          }),
      )
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            resolveAlpaca = resolve
          }),
      )

    render(<DataManagement />)
    // 等文件列表加载完、首个文件被自动选中，导出按钮才脱离 noFileSelected 守卫。
    const jsonlBtn = await screen.findByRole('button', { name: /导出 JSONL/ })
    await waitFor(() => expect(jsonlBtn).not.toBeDisabled())
    const alpacaBtn = screen.getByRole('button', { name: /导出 Alpaca/ })

    // 两只独立按钮各自导出，先后发起、都在飞。
    fireEvent.click(jsonlBtn)
    fireEvent.click(alpacaBtn)
    await waitFor(() => expect(spies.exportData).toHaveBeenCalledTimes(2))
    expect(spies.exportData).toHaveBeenNthCalledWith(1, 'train_data.json', './exports', ['jsonl'])
    expect(spies.exportData).toHaveBeenNthCalledWith(2, 'train_data.json', './exports', ['alpaca'])

    // alpaca 先回 ⇒ 旧实现 setExportingFormat('')，JSONL 按钮被提前摘掉 loading。
    await act(async () => {
      resolveAlpaca({})
    })

    // JSONL 仍在飞：按钮必须还带 loading（旧实现已被清掉 ⇒ 精确红）。
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /导出 JSONL/ }).className).toContain(
        'ant-btn-loading',
      ),
    )
    // 再点也不能发出第三次导出。
    fireEvent.click(screen.getByRole('button', { name: /导出 JSONL/ }))
    await act(async () => {
      resolveJsonl({})
    })
    expect(spies.exportData).toHaveBeenCalledTimes(2)
  })
})
