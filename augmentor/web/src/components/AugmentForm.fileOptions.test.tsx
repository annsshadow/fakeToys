// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * AugmentForm 输入数据集三态（t325）
 *
 * 改前 `getDataFiles().then(setFiles).catch(toast)`：首载失败只弹一条转瞬即逝的
 * message，输入框空着、无重试、无空态指引，用户分不清「加载失败」与「真的没有数据」。
 * 这里钉住与 t235 六页一致的持久错误 + 重试、空态指引 + 刷新、成功不闪空。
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
  getProgress: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [] })
  spies.getProgress = vi.fn().mockResolvedValue({ status: 'no_checkpoint' })
  return {
    ...actual,
    getDataFiles: spies.getDataFiles,
    getProgress: spies.getProgress,
  }
})

import AugmentForm from './AugmentForm'

beforeEach(() => {
  spies.getDataFiles.mockReset()
  spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('AugmentForm 输入数据集三态（t325）', () => {
  it('① 首载失败显示持久错误与后端 detail，点重试后恢复且不闪空态', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })
    render(<AugmentForm />)

    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()

    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument())
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '输入数据集' }))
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
    render(<AugmentForm />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(1))
    fireEvent.click(screen.getByRole('button', { name: /刷新文件列表/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('temporary outage')).toBeInTheDocument()
    fireEvent.mouseDown(screen.getByRole('combobox', { name: '输入数据集' }))
    expect(
      Array.from(document.querySelectorAll('.ant-select-item-option-content')).some(
        (el) => el.textContent === 'seed.json',
      ),
    ).toBe(true)
  })

  it('③ 真空列表给出「数据管理」指引与刷新按钮', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })
    render(<AugmentForm />)

    expect(await screen.findByText(/还没有数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('④ 挂起时既不显示空态也不显示错误；成功加载不闪空态', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))
    render(<AugmentForm />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
  })
})
