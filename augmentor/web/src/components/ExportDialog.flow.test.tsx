// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * ExportDialog 导出闭环（t559）
 *
 * 覆盖：成功预览、成功导出、导出失败（服务端原因可见 + 按钮恢复 + 无重复提交）、
 * 取消/关闭，以及一个确定性缺陷——预览在飞时换数据集，旧响应无序号作废会回填到新
 * 数据集名下（Export 页已用 previewSeq 修过同类问题，Dialog 漏修）。
 */
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'
import { afterEach, describe, expect, it, vi } from 'vitest'

import ExportDialog from './ExportDialog'
import type { ExportPreviewResponse } from '../types/api'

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
  batchExport: vi.fn(),
  previewExport: vi.fn(),
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  return { ...actual, batchExport: spies.batchExport, previewExport: spies.previewExport }
})

const PREVIEW: ExportPreviewResponse = {
  format: 'jsonl',
  original_data: [],
  converted_data: [{ instruction: '甲文件的问题', output: '甲文件的回答' }],
  format_info: {
    format: 'jsonl',
    total_items: 3,
    preview_items: 1,
    fields: ['instruction', 'output'],
    required_fields: [],
  },
  warnings: [],
}

/** 手动 Promise：把「在飞」窗口撑开，用于竞态与按钮恢复断言 */
function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (reason?: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

function fillOutputDir() {
  fireEvent.change(screen.getByPlaceholderText('例如 exports'), {
    target: { value: 'exports' },
  })
}

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
  // clearAllMocks 只清调用记录不清实现：上例的 mockReturnValue 会泄漏到本例，
  // 必须 mockReset 归还成空实现（本文件每个用例都自己设实现）。
  spies.batchExport.mockReset()
  spies.previewExport.mockReset()
})

describe('ExportDialog 导出闭环（t559）', () => {
  it('成功预览：填好格式后预览，转换表与条数标签出现', async () => {
    spies.previewExport.mockResolvedValue(PREVIEW)
    render(<ExportDialog inputFile="a.json" open onClose={() => {}} />)

    fireEvent.click(screen.getByRole('button', { name: /预\s*览/ }))

    expect(await screen.findByText('甲文件的问题')).toBeInTheDocument()
    expect(screen.getByText('共 3 条')).toBeInTheDocument()
    expect(screen.getByText('预览 1 条')).toBeInTheDocument()
    expect(spies.previewExport).toHaveBeenCalledWith('a.json', 'jsonl')
  })

  it('成功导出：填输出目录后导出，调用 batchExport 并关闭对话框', async () => {
    spies.batchExport.mockResolvedValue({ success: true })
    const onClose = vi.fn()
    render(<ExportDialog inputFile="a.json" open onClose={onClose} />)

    fillOutputDir()
    fireEvent.click(screen.getByRole('button', { name: /导\s*出/ }))

    await waitFor(() =>
      expect(spies.batchExport).toHaveBeenCalledWith({ dataset: 'a.json' }, 'exports', ['jsonl']),
    )
    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1))
  })

  it('导出失败：服务端原因可见、按钮恢复、加载期间无重复提交', async () => {
    const pending = deferred<unknown>()
    spies.batchExport.mockReturnValue(pending.promise)
    const errSpy = vi.spyOn(message, 'error')
    const detail = '输出目录不在白名单内'
    const error = { response: { status: 403, data: { detail } } }

    render(<ExportDialog inputFile="a.json" open onClose={() => {}} />)
    fillOutputDir()
    const exportBtn = screen.getByRole('button', { name: /导\s*出/ })
    fireEvent.click(exportBtn)
    await waitFor(() => expect(spies.batchExport).toHaveBeenCalledTimes(1))

    // 加载期间按钮 disabled，再点不应产生第二次调用
    fireEvent.click(exportBtn)
    expect(spies.batchExport).toHaveBeenCalledTimes(1)

    // 服务端拒绝：detail 必须原样透传给用户
    await act(async () => {
      pending.reject(error)
    })
    await waitFor(() => expect(errSpy).toHaveBeenCalledWith(expect.stringContaining(detail)))
    // 失败后按钮恢复可点。不看 .ant-btn-loading-icon：antd 退出动画会短暂留下
    // motion-leave 节点（含 loading 图标），断言 disabled 才是稳定的可证伪信号。
    await waitFor(() => expect(exportBtn).not.toBeDisabled())
    errSpy.mockRestore()
  })

  it('取消/关闭：点取消只回调 onClose，不发起导出', async () => {
    const onClose = vi.fn()
    render(<ExportDialog inputFile="a.json" open onClose={onClose} />)

    fireEvent.click(screen.getByRole('button', { name: /取\s*消/ }))

    expect(onClose).toHaveBeenCalledTimes(1)
    expect(spies.batchExport).not.toHaveBeenCalled()
  })
})

describe('ExportDialog 缺陷：预览在飞时换数据集', () => {
  it('旧数据集的预览响应不得回填到新数据集名下', async () => {
    const pending = deferred<ExportPreviewResponse>()
    spies.previewExport.mockReturnValue(pending.promise)

    const { rerender } = render(<ExportDialog inputFile="a.json" open onClose={() => {}} />)
    fireEvent.click(screen.getByRole('button', { name: /预\s*览/ }))
    await waitFor(() => expect(spies.previewExport).toHaveBeenCalledWith('a.json', 'jsonl'))

    // 切到 b.jsonl：a.json 的在飞预览此刻已作废
    rerender(<ExportDialog inputFile="b.jsonl" open onClose={() => {}} />)
    await act(async () => {
      pending.resolve(PREVIEW)
    })

    expect(screen.queryByText('甲文件的问题')).toBeNull()
  })
})

/**
 * t462：同一次打开里换格式后预览失败的旧表残留。
 * 改前 catch 只 toast：A 格式成功后切到 B、预览失败，A 的转换表继续显示，
 * 用户会误以为是 B 的预览结果。
 */
describe('ExportDialog 预览失败清旧表（t462）', () => {
  it('A 格式预览成功后切到 B 且预览失败：旧表消失且持久错误面出现', async () => {
    spies.previewExport.mockResolvedValueOnce(PREVIEW).mockRejectedValueOnce({
      response: { status: 422, data: { detail: 'unsupported format' } },
    })
    render(<ExportDialog inputFile="a.json" open onClose={() => {}} />)

    fireEvent.click(screen.getByRole('button', { name: /预\s*览/ }))
    expect(await screen.findByText('甲文件的问题')).toBeInTheDocument()

    fireEvent.mouseDown(document.querySelector('.ant-select')!)
    fireEvent.click(await screen.findByText('Alpaca'))
    fireEvent.click(screen.getByRole('button', { name: /预\s*览/ }))

    expect(await screen.findByText('预览失败')).toBeInTheDocument()
    expect(screen.getByText('unsupported format')).toBeInTheDocument()
    expect(screen.queryByText('甲文件的问题')).not.toBeInTheDocument()
    expect(screen.queryByText('共 3 条')).not.toBeInTheDocument()
    expect(spies.previewExport).toHaveBeenLastCalledWith('a.json', 'alpaca')
  })
})
