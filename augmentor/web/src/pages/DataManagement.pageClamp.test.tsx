// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 页码越界自动回退（T119）
 *
 * 存在理由：`page` 只在用户点分页时变。删除第 2 页最后一条后 total 从 21 掉到 20，
 * 页面仍停在第 2 页 ⇒ 列表请求打到一个不存在的页，表格变空，用户得手动点回第 1 页。
 * 同一处也覆盖「每页条数改大后页码越界」。这一份用例钉住：删除导致页数缩水时，
 * 最后一次 `loadData` 的页码必须是有效页（1）。
 *
 * 证伪方式：旧实现没有越界回退，最后一次调用仍是第 2 页（红）。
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

const fx = vi.hoisted(() => {
  const state = { total: 21 }
  return {
    state,
    row: { instruction: '第二页的问题', output: '第二页的回答' },
    spies: {
      getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
      loadData: null as unknown as ReturnType<typeof vi.fn>,
      deleteDataItem: null as unknown as ReturnType<typeof vi.fn>,
    },
  }
})

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'a.json' }] })
  fx.spies.loadData = vi.fn().mockImplementation((_file: string, page: number) =>
    Promise.resolve({
      items:
        page === 2
          ? [fx.row]
          : Array.from({ length: 20 }, (_, i) => ({ instruction: `第${i}条`, output: '答' })),
      indices: page === 2 ? [20] : Array.from({ length: 20 }, (_, i) => i),
      total: fx.state.total,
    }),
  )
  fx.spies.deleteDataItem = vi.fn().mockImplementation(() => {
    fx.state.total = 20
    return Promise.resolve({ success: true, message: 'ok' })
  })
  return {
    ...actual,
    getDataFiles: fx.spies.getDataFiles,
    loadData: fx.spies.loadData,
    deleteDataItem: fx.spies.deleteDataItem,
  }
})

import DataManagement from './DataManagement'

const { state, spies } = fx

beforeEach(() => {
  state.total = 21
  spies.loadData.mockClear()
  spies.deleteDataItem.mockClear()
})

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('DataManagement 页码越界', () => {
  it('删掉最后一页最后一条后，页码回退到有效页而不是停在空页', async () => {
    const { container } = render(<DataManagement />)
    const select = container.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(select.value).toBe('a.json'), { timeout: 10000 })
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('a.json', 1, 20, ''))

    fireEvent.click(await screen.findByRole('button', { name: 'Page 2' }))
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('a.json', 2, 20, ''))

    // 删掉第 2 页唯一一条：total 21 → 20，第 2 页不再存在
    fireEvent.click(screen.getByRole('button', { name: '删除这条数据' }))
    // 行内先过 Popconfirm，handleDelete 再弹 Modal.confirm；按钮按 DOM 结构取，避开中英文案差异
    const popOk = await waitFor(() => {
      const el = document.querySelector('.ant-popconfirm .ant-btn-primary') as HTMLElement
      expect(el).toBeTruthy()
      return el
    })
    fireEvent.click(popOk)
    const modalOk = await waitFor(() => {
      const el = document.querySelector('.ant-modal-confirm-btns .ant-btn-primary') as HTMLElement
      expect(el).toBeTruthy()
      return el
    })
    fireEvent.click(modalOk)
    await waitFor(() => expect(spies.deleteDataItem).toHaveBeenCalledTimes(1))
    await waitFor(() => expect(spies.loadData).toHaveBeenLastCalledWith('a.json', 1, 20, ''))
  })
})
