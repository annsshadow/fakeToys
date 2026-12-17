// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `Security` 切数据集时的残留结果（T127）
 *
 * 存在理由：脱敏 / 审计的结果是「对某一份数据集」的结论，而文件切换只改了 `file`
 * 一个状态，结果卡原样留着 ⇒ 用户换到另一份文件后，屏幕上仍挂着上一份的命中统计
 * 与就绪结论，读起来像是新文件的结果（同一处交互在 Quality、DataManagement 已修过，
 * 这一页漏了）。
 *
 * 证伪方式：对 a.json 跑一次脱敏（出现「命中样本」），再切到 b.jsonl；旧实现里那张
 * 统计卡仍在（红），切换时清空结果后消失（绿）。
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
  getPiiPatterns: null as unknown as ReturnType<typeof vi.fn>,
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  sanitizeData: null as unknown as ReturnType<typeof vi.fn>,
  auditDataset: null as unknown as ReturnType<typeof vi.fn>,
  checkLeakage: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getPiiPatterns = vi.fn().mockResolvedValue({ default: ['email'], extra: [] })
  spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  spies.sanitizeData = vi.fn()
  spies.auditDataset = vi.fn()
  spies.checkLeakage = vi.fn()
  return {
    ...actual,
    getPiiPatterns: spies.getPiiPatterns,
    getDataFiles: spies.getDataFiles,
    sanitizeData: spies.sanitizeData,
    auditDataset: spies.auditDataset,
    checkLeakage: spies.checkLeakage,
  }
})

// DataList 替身：两只按钮分别把两份文件选进父组件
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

import Security from './Security'

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('Security 切数据集清残留结果', () => {
  it('换文件后不再显示上一份文件的脱敏统计', async () => {
    spies.sanitizeData.mockResolvedValue({
      items: [],
      report: { total_items: 100, touched_items: 30, matches: { email: 12 }, total_matches: 12 },
    })

    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())

    fireEvent.click(screen.getByTestId('pick-a'))
    fireEvent.click(screen.getByRole('button', { name: /隐私脱敏/ }))
    expect(await screen.findByText('命中样本')).toBeInTheDocument()

    // 换到另一份数据集：上一份的结论必须消失，否则会被读成新文件的结果
    fireEvent.click(screen.getByTestId('pick-b'))
    await waitFor(() => expect(screen.queryByText('命中样本')).not.toBeInTheDocument())
  })
})
