// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Export 页批量导出闭环（t559）
 *
 * 覆盖：批量多文件、成功结果列表、失败后服务端原因可见，以及一个确定性缺陷——
 * 批量导出失败时不清空上一轮成功的 batchResult，失败后仍显示旧「导出结果」列表，
 * 看起来像本次也成功了（与项目 stale preview / stale result 同族）。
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
  spies.getDataFiles = vi.fn().mockResolvedValue({
    files: [{ name: 'a.json' }, { name: 'b.jsonl' }],
  })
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

// DataList 替身：一只按钮选 a.json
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

/** 从 antd Select 的下拉层里点掉一个可见选项 */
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
  // clearAllMocks 不清实现：上例的 mockReturnValue 会泄漏到本例，mockReset 归还空实现。
  // getExportFormats/getDataFiles 的默认值在 vi.mock 工厂里设，不能 reset（否则后续用例无数据）。
  spies.batchExport.mockReset()
  spies.previewExport.mockReset()
})

describe('Export 批量导出闭环（t559）', () => {
  it('多文件 + 多格式批量导出成功，结果列表逐项渲染', async () => {
    spies.batchExport.mockResolvedValue({
      success: true,
      results: {
        'a.json': { jsonl: 'out/a.jsonl', alpaca: 'out/a.alpaca' },
        'b.jsonl': { jsonl: 'out/b.jsonl' },
      },
    })

    render(<Export />)
    await waitFor(() => expect(spies.getExportFormats).toHaveBeenCalled())

    // 批量表单：三只 Form.Item 依次是 files / formats / outputDir
    // 第一只 .ant-select 是「预览格式」，批量 files / formats 是后面两只
    const selects = document.querySelectorAll('.ant-select')
    const filesSelect = selects[1]
    const formatsSelect = selects[2]
    fireEvent.mouseDown(filesSelect)
    await pickOption('a.json')
    await pickOption('b.jsonl')
    fireEvent.mouseDown(formatsSelect)
    await pickOption('jsonl')
    fireEvent.change(screen.getByPlaceholderText('输出目录'), {
      target: { value: 'exports' },
    })
    fireEvent.click(screen.getByRole('button', { name: /批量导出/ }))

    await waitFor(() =>
      expect(spies.batchExport).toHaveBeenCalledWith(
        { 'a.json': 'a.json', 'b.jsonl': 'b.jsonl' },
        'exports',
        ['jsonl'],
      ),
    )
    expect(await screen.findByText('导出结果')).toBeInTheDocument()
    // 结果列表每行渲染成 `jsonl: out/a.jsonl` 的 Tag，用唯一路径文本定位；
    // 裸 'a.json' 会同时命中 Select 标签 / 下拉选项 / 结果 Tag，多重匹配必红。
    expect(screen.getByText('jsonl: out/a.jsonl')).toBeInTheDocument()
    expect(screen.getByText('jsonl: out/b.jsonl')).toBeInTheDocument()
  })

  it('批量导出被服务端拒绝：原因可见、按钮恢复', async () => {
    const pending = deferred<unknown>()
    spies.batchExport.mockReturnValue(pending.promise)
    const errSpy = vi.spyOn(message, 'error')
    const detail = '输出目录不在白名单'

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
    const submit = screen.getByRole('button', { name: /批量导出/ })
    fireEvent.click(submit)
    await waitFor(() => expect(spies.batchExport).toHaveBeenCalledTimes(1))

    await act(async () => {
      pending.reject({ response: { status: 403, data: { detail } } })
    })
    await waitFor(() => expect(errSpy).toHaveBeenCalledWith(expect.stringContaining(detail)))
    await waitFor(() => expect(submit).not.toBeDisabled())
    errSpy.mockRestore()
  })
})

describe('Export 缺陷：批量失败残留上一轮结果', () => {
  it('先成功后失败，失败后不得继续显示上一轮的导出结果', async () => {
    const pending = deferred<unknown>()
    spies.batchExport
      .mockResolvedValueOnce({
        success: true,
        results: { 'a.json': { jsonl: 'out/a.jsonl' } },
      })
      .mockReturnValueOnce(pending.promise)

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
    const submit = screen.getByRole('button', { name: /批量导出/ })

    // 第一次：成功，结果列表出现
    fireEvent.click(submit)
    expect(await screen.findByText('导出结果')).toBeInTheDocument()
    expect(screen.getByText('jsonl: out/a.jsonl')).toBeInTheDocument()

    // 第二次：失败。上一轮结果必须消失，否则看起来像本次也成功了
    await waitFor(() => expect(submit).not.toBeDisabled())
    fireEvent.click(submit)
    await waitFor(() => expect(spies.batchExport).toHaveBeenCalledTimes(2))
    await act(async () => {
      pending.reject({ response: { status: 400, data: { detail: '目录非法' } } })
    })
    await waitFor(() => expect(screen.queryByText('jsonl: out/a.jsonl')).toBeNull())
  })
})
