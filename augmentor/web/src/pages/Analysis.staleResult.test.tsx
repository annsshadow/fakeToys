// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `Analysis` 切数据集时的残留结果（T148）
 *
 * 存在理由：本页的文件下拉只改 `selectedFile`，随后重新跑一次 analyze；但各动作的结果
 * （清洗、基准、画像、评估、检索、语义、影响、字段统计、特征、对比、图表）都是「对某一
 * 份文件」的结论，切文件后原样留在页面上 ⇒ 用户换了数据集，看到的却还是上一份的清洗计数
 * 与图表，读起来像是新文件的结果（Quality / DataManagement / Security / Export /
 * ExportDialog 已按同一口径修过，本页是剩下的那一处）。
 *
 * 证伪方式：对 a.json 跑一次清洗（出现「原始 N」标签），再切到 b.jsonl；旧实现里那组标签
 * 仍在（红），切文件时清空结果后消失（绿）。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, waitFor } from '@testing-library/react'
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

vi.mock('echarts-for-react/lib/core', () => ({ default: () => <div data-testid="echarts-stub" /> }))

const spies = vi.hoisted(() => ({
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  analyzeData: null as unknown as ReturnType<typeof vi.fn>,
  cleanData: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  spies.analyzeData = vi.fn().mockResolvedValue({
    coverage_analysis: {},
    statistics: {
      total_items: 3,
      avg_length: 5,
      min_length: 1,
      max_length: 9,
      unique_words: 3,
      top_words: {},
    },
    dedup_report: { original_count: 3, deduplicated_count: 3, removed_count: 0, removal_rate: 0 },
  })
  spies.cleanData = vi.fn().mockResolvedValue({
    original_count: 7,
    cleaned_count: 6,
    dropped_count: 1,
    changed_count: 0,
    // 回执经 zod 校验，六个键都要在（少一个会被判成坏回执而不是渲染）
    language_distribution: {},
    issues: {},
  })
  return {
    ...actual,
    getDataFiles: spies.getDataFiles,
    analyzeData: spies.analyzeData,
    cleanData: spies.cleanData,
  }
})

import Analysis from './Analysis'

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

async function pickFile(container: HTMLElement, label: string) {
  fireEvent.mouseDown(container.querySelector('.ant-select')!)
  // 关掉的下拉会带着离场动画留在 DOM 里，两份选项文案相同 ⇒ 只取最后创建的那份
  // （同 Analysis.test.tsx::pickInNthSelect 记的理由）
  const dropdowns = () => document.querySelectorAll('.ant-select-dropdown')
  await waitFor(() => {
    const last = dropdowns()[dropdowns().length - 1]
    expect(
      Array.from(last?.querySelectorAll('.ant-select-item-option') ?? []).some(
        (el) => el.textContent === label,
      ),
    ).toBe(true)
  })
  const last = dropdowns()[dropdowns().length - 1]
  const option = Array.from(last.querySelectorAll('.ant-select-item-option')).find(
    (el) => el.textContent === label,
  )!
  fireEvent.click(option)
}

describe('Analysis 切数据集清残留结果', () => {
  it('换文件后不再显示上一份文件的清洗结果', async () => {
    const { container } = render(<Analysis />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())

    await pickFile(container, 'a.json')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))

    // 「运行数据清洗」按钮
    const cleanBtn = Array.from(document.querySelectorAll('button')).find((b) =>
      b.textContent?.includes('运行数据清洗'),
    )!
    fireEvent.click(cleanBtn)
    await waitFor(() => expect(spies.cleanData).toHaveBeenCalled())
    await waitFor(() => expect(document.body.textContent).toContain('原始 7'))

    await pickFile(container, 'b.jsonl')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('b.jsonl'))
    await waitFor(() => expect(document.body.textContent).not.toContain('原始 7'))
  })
})
