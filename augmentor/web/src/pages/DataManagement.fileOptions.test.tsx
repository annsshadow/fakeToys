// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 文件列表的三态（t235）
 *
 * 改前 `getDataFiles().then(setFiles).catch(toast)`：首载失败时 files=[] 且 total=0，
 * 表格看起来就是「没有数据」；真空列表没有任何指引；刷新失败也没有持久错误。
 * 这一份把三态与「刷新失败保留已选项」钉在页面层：
 * ① 失败 → 持久错误 Alert（带 detail + 重试），不得冒充空态；
 * ② 真空 → 指引 + 刷新；
 * ③ 挂起 → 两者皆无；
 * ④ 成功路径仍是「默认选中第一份」（t516 的既有行为不回归）。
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
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'a.json' }] })
  fx.spies.loadData = vi.fn().mockResolvedValue({ items: [], indices: [], total: 0 })
  return { ...actual, getDataFiles: fx.spies.getDataFiles, loadData: fx.spies.loadData }
})

import DataManagement from './DataManagement'

const { spies } = fx

beforeEach(() => {
  spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }] })
  spies.loadData.mockResolvedValue({ items: [], indices: [], total: 0 })
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('DataManagement 文件列表三态（t235）', () => {
  it('① 首载失败显示持久错误 Alert（带 detail）而不是空态；重试重新取数', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })

    render(<DataManagement />)

    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()

    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }] })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument())
  })

  it('② 真空列表给出指引与刷新按钮', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })

    render(<DataManagement />)

    expect(await screen.findByText(/还没有数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('③ 挂起时既不显示空态也不显示错误', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))

    render(<DataManagement />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
  })

  it('④ 成功路径不回归：默认选中第一份文件', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })

    const { container } = render(<DataManagement />)
    const select = container.querySelector('select') as HTMLSelectElement

    await waitFor(() => expect(select.value).toBe('a.json'), { timeout: 10000 })
  })
})
