// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * ExportDialog 的失败出口：导出被后端拒绝（例如输出目录不在白名单内时的
 * 403）必须变成用户看得见的错误提示，而不是留在对话框里无声无息。
 */

import { fireEvent, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'
import { afterEach, describe, expect, it, vi } from 'vitest'

import ExportDialog from './ExportDialog'

// jsdom 没有 matchMedia / ResizeObserver：antd 的 Form/Modal 挂载期会用到。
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

afterEach(() => {
  message.destroy()
})

describe('ExportDialog 导出失败', () => {
  it('导出被后端拒绝时把错误提示给用户，而不是静默留在对话框里', async () => {
    spies.batchExport.mockRejectedValue(new Error('Request failed with status code 403'))
    const errSpy = vi.spyOn(message, 'error')

    render(<ExportDialog inputFile="aug_probe.json" open onClose={() => {}} />)
    fireEvent.change(screen.getByPlaceholderText('例如 exports'), {
      target: { value: 'exports' },
    })
    // antd 在两个汉字之间插空格 ⇒ 可访问名是「导 出」
    fireEvent.click(screen.getByRole('button', { name: /导\s*出/ }))

    await waitFor(() => expect(spies.batchExport).toHaveBeenCalledTimes(1))
    await waitFor(() => expect(errSpy).toHaveBeenCalledTimes(1))
    errSpy.mockRestore()
  })
})

describe('ExportDialog 换数据集清残留预览', () => {
  it('关掉对话框、换一份数据集再打开，不显示上一份的预览', async () => {
    spies.previewExport.mockResolvedValue({
      format: 'jsonl',
      original_data: [],
      converted_data: [{ instruction: '甲文件的问题', output: '甲文件的回答' }],
      format_info: {
        format: 'jsonl',
        total_items: 2,
        preview_items: 1,
        fields: [],
        required_fields: [],
      },
      warnings: [],
    })

    const { rerender } = render(<ExportDialog inputFile="a.json" open onClose={() => {}} />)
    fireEvent.click(screen.getByRole('button', { name: /预\s*览/ }))
    expect(await screen.findByText('甲文件的问题')).toBeInTheDocument()

    // 关闭 → 换文件 → 重新打开：预览属于 a.json，不能跟到 b.jsonl 名下
    rerender(<ExportDialog inputFile="a.json" open={false} onClose={() => {}} />)
    rerender(<ExportDialog inputFile="b.jsonl" open onClose={() => {}} />)
    await waitFor(() => expect(screen.queryByText('甲文件的问题')).not.toBeInTheDocument())
  })
})
