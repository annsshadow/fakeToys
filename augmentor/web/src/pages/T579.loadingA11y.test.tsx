// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t579：异步操作按钮的忙碌/禁用态语义（WCAG 4.1.2 Name, Role, Value）
 *
 * antd6 的 `loading` 按钮在 DOM 上 `disabled=false`，且不带 `aria-busy` /
 * `aria-disabled`。虽然 antd 内部拦截了点击，但屏幕阅读器用户读到的是
 * 「按钮可操作」，无法感知它正处于忙碌态。项目层对两个异步长操作按钮
 * （预览转换结果 / 批量导出）显式补上状态语义。
 *
 * 这两只按钮已有 `disabled={busy === 对方}` 的互斥，本测试只验忙碌态语义。
 */
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'
import { afterEach, describe, expect, it, vi } from 'vitest'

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
  getExportFormats: null as unknown as ReturnType<typeof vi.fn>,
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  previewExport: null as unknown as ReturnType<typeof vi.fn>,
  batchExport: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getExportFormats = vi.fn().mockResolvedValue({ formats: ['jsonl', 'alpaca'] })
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'a.json' }] })
  spies.previewExport = vi.fn()
  spies.batchExport = vi.fn()
  return {
    ...actual,
    getExportFormats: spies.getExportFormats,
    getDataFiles: spies.getDataFiles,
    previewExport: spies.previewExport,
    batchExport: spies.batchExport,
  }
})

vi.mock('../components/DataList', () => ({
  default: (props: { onChange: (v: string) => void }) => (
    <button type="button" data-testid="pick-file" onClick={() => props.onChange('a.json')}>
      pick
    </button>
  ),
}))
vi.mock('../components/ExportDialog', () => ({
  default: () => <div data-testid="export-dialog" />,
}))

import Export from './Export'

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (reason?: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

async function pickOption(text: string) {
  await waitFor(() => expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument())
  const options = Array.from(document.querySelectorAll('.ant-select-item-option'))
  const target = options.find((el) => el.textContent === text)
  expect(target, `option ${text} should exist`).toBeTruthy()
  fireEvent.click(target!)
}

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
  spies.batchExport.mockReset()
  spies.previewExport.mockReset()
})

describe('t579 异步按钮忙碌态语义', () => {
  it('预览按钮在请求在飞时暴露 aria-busy/aria-disabled，完成后复原', async () => {
    const pending = deferred<unknown>()
    spies.previewExport.mockReturnValue(pending.promise)

    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))

    const btn = screen.getByRole('button', { name: /预览转换结果/ })
    fireEvent.click(btn)
    await waitFor(() => expect(spies.previewExport).toHaveBeenCalledTimes(1))

    // 忙碌态必须可被辅助技术感知：antd6 loading 按钮 DOM 默认没有这两个属性
    expect(btn).toHaveAttribute('aria-busy', 'true')
    expect(btn).toHaveAttribute('aria-disabled', 'true')

    await act(async () => {
      pending.resolve({ converted_data: [], warnings: [], format_info: {} })
    })
    await waitFor(() => expect(btn).toHaveAttribute('aria-busy', 'false'))
    expect(btn).toHaveAttribute('aria-disabled', 'false')
  })

  it('批量导出按钮在请求在飞时暴露 aria-busy/aria-disabled，完成后复原', async () => {
    const pending = deferred<unknown>()
    spies.batchExport.mockReturnValue(pending.promise)

    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())
    const selects = document.querySelectorAll('.ant-select')
    fireEvent.mouseDown(selects[1])
    await pickOption('a.json')
    fireEvent.mouseDown(selects[2])
    await pickOption('jsonl')
    fireEvent.change(screen.getByPlaceholderText('输出目录'), {
      target: { value: 'exports' },
    })

    const btn = screen.getByRole('button', { name: /批量导出/ })
    fireEvent.click(btn)
    await waitFor(() => expect(spies.batchExport).toHaveBeenCalledTimes(1))

    expect(btn).toHaveAttribute('aria-busy', 'true')
    expect(btn).toHaveAttribute('aria-disabled', 'true')

    await act(async () => {
      pending.resolve({ success: true, results: {} })
    })
    await waitFor(() => expect(btn).toHaveAttribute('aria-busy', 'false'))
    expect(btn).toHaveAttribute('aria-disabled', 'false')
  })
})
