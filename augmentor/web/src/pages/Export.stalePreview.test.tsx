// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `Export` 切数据集 / 换格式时的残留预览（T134）
 *
 * 存在理由：预览结果是对「某一份文件 + 某一个目标格式」的结论，而切换文件或换格式只改了
 * 选择状态，`preview` 原样留在页面上 ⇒ 用户换到另一份文件后，表格里仍是上一份的转换结果，
 * 甚至带着「共 N 条」这类计数，读起来像是新文件的读数（Quality、DataManagement、Security
 * 已按同一口径修过）。
 *
 * 证伪方式：对 a.json 预览成功（出现「共 2 条」），再切到 b.jsonl（或把格式换成 alpaca）；
 * 旧实现里那两张标签仍在（红），切换时清空预览后消失（绿）。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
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
  getExportFormats: null as unknown as ReturnType<typeof vi.fn>,
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  previewExport: null as unknown as ReturnType<typeof vi.fn>,
  batchExport: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getExportFormats = vi.fn().mockResolvedValue({ formats: ['jsonl', 'alpaca'] })
  spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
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

// DataList 替身：两只按钮分别选 a.json / b.jsonl
vi.mock('../components/DataList', () => ({
  default: (props: { onChange: (v: string) => void }) => (
    <>
      <button type="button" data-testid="pick-a" onClick={() => props.onChange('a.json')}>
        pick a
      </button>
      <button type="button" data-testid="pick-b" onClick={() => props.onChange('b.jsonl')}>
        pick b
      </button>
    </>
  ),
}))
vi.mock('../components/ExportDialog', () => ({
  default: () => <div data-testid="export-dialog" />,
}))

import Export from './Export'

const PREVIEW = {
  format: 'jsonl',
  original_data: [],
  converted_data: [{ instruction: '问', output: '答' }],
  format_info: {
    format: 'jsonl',
    total_items: 2,
    preview_items: 1,
    fields: [],
    required_fields: [],
  },
  warnings: [],
}

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('Export 切换选择后清残留预览', () => {
  it('切换数据集后不再显示上一份文件的预览与计数', async () => {
    spies.previewExport.mockResolvedValue(PREVIEW)

    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())

    fireEvent.click(screen.getByTestId('pick-a'))
    fireEvent.click(screen.getByRole('button', { name: /预览转换结果/ }))
    expect(await screen.findByText('共 2 条')).toBeInTheDocument()

    fireEvent.click(screen.getByTestId('pick-b'))
    await waitFor(() => expect(screen.queryByText('共 2 条')).not.toBeInTheDocument())
  })

  it('换目标格式后不再显示上一格式的预览', async () => {
    spies.previewExport.mockResolvedValue(PREVIEW)

    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())

    fireEvent.click(screen.getByTestId('pick-a'))
    fireEvent.click(screen.getByRole('button', { name: /预览转换结果/ }))
    expect(await screen.findByText('共 2 条')).toBeInTheDocument()

    // 换格式下拉：antd v6 的 Select 根节点是 .ant-select（v5 的 .ant-select-selector 已移除），
    // 页面第一只就是预览格式；选项渲染在 body 里的下拉层
    fireEvent.mouseDown(document.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    const options = Array.from(document.querySelectorAll('.ant-select-item-option'))
    const target = options.find((el) => el.textContent === 'alpaca')!
    fireEvent.click(target)

    await waitFor(() => expect(screen.queryByText('共 2 条')).not.toBeInTheDocument())
  })
})
