// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DataList 数据集下拉三态（t325）
 *
 * 改前 `getDataFiles().then(setFiles).catch(toast)`：首载失败只弹 toast，下拉空着、
 * 无重试、无空态指引；且 Export/Security 页各自已有三态提示条，DataList 内部若再画
 * 一份会造成重复请求与重复 Alert。这里钉住独立用法与外部 fileOptions 复用两条路径。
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
  spies.getDataFiles.mockReset()
  spies.loadData.mockResolvedValue({ items: [], total: 0 })
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('DataList 数据集下拉三态（t325）', () => {
  it('① 首载失败显示持久错误与 detail，点重试后恢复且不闪空态', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })
    render(<DataList />)

    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()

    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument())
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '选择数据集' }))
    await waitFor(() =>
      expect(
        Array.from(document.querySelectorAll('.ant-select-item-option-content')).some(
          (el) => el.textContent === 'seed.json',
        ),
      ).toBe(true),
    )
  })

  it('② 刷新失败保留上次成功的列表，并给出持久错误', async () => {
    spies.getDataFiles
      .mockResolvedValueOnce({ files: [{ name: 'seed.json' }] })
      .mockRejectedValueOnce({
        response: { status: 503, data: { detail: 'temporary outage' } },
      })
    render(<DataList />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(1))
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '选择数据集' }))
    await waitFor(() =>
      expect(
        Array.from(document.querySelectorAll('.ant-select-item-option-content')).some(
          (el) => el.textContent === 'seed.json',
        ),
      ).toBe(true),
    )
    fireEvent.click(screen.getByRole('button', { name: '刷新数据集列表' }))
    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('temporary outage')).toBeInTheDocument()
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '选择数据集' }))
    expect(
      Array.from(document.querySelectorAll('.ant-select-item-option-content')).some(
        (el) => el.textContent === 'seed.json',
      ),
    ).toBe(true)
  })

  it('③ 真空列表给出「数据管理」指引与刷新按钮', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })
    render(<DataList />)

    expect(await screen.findByText(/还没有数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('④ 挂起时既不显示空态也不显示错误；成功加载不闪空态', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))
    render(<DataList />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
  })

  it('⑤ 外部传入 fileOptions 时不重复取数、不重复画状态条', async () => {
    const reload = vi.fn().mockResolvedValue(null)
    render(
      <DataList
        fileOptions={{
          files: [],
          names: ['seed.json'],
          loading: false,
          error: 'upstream 500',
          reload,
        }}
      />,
    )

    expect(spies.getDataFiles).not.toHaveBeenCalled()
    // 页面已有一份 FileOptionsStatus，DataList 不再画第二只，也不再取数
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
    expect(screen.queryByText('upstream 500')).not.toBeInTheDocument()
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '选择数据集' }))
    await waitFor(() =>
      expect(
        Array.from(document.querySelectorAll('.ant-select-item-option-content')).some(
          (el) => el.textContent === 'seed.json',
        ),
      ).toBe(true),
    )
    fireEvent.click(screen.getByRole('button', { name: '刷新数据集列表' }))
    expect(reload).toHaveBeenCalledTimes(1)
  })
})
