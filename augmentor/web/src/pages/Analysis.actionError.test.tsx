// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `Analysis` 动作失败的 B 模式（t241 A1）
 *
 * 缺陷形状：动作结果绑定输入（文件/参照集/检索词/预设），失败时旧结果仍挂在页面上
 * ⇒ 用户以为看到的是这次的结果；且失败只在 toast 里一闪而过，不可重试。
 * 期望：失败即清空该动作旧结果，页面内错误面（标题+细节+重试）与结果互斥；
 * 重试成功后错误面消失、新结果出现；换文件时错误面一并清掉。
 *
 * 证伪方式：对 a.json 先成功跑一次清洗（出现「原始 7」），第二次让 cleanData
 * 失败 ⇒ 旧版仍显示「原始 7」且无重试按钮（红）；修复后标签消失、错误面出现，
 * 点重试成功后标签回来、错误面消失（绿）。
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

const CLEAN = {
  original_count: 7,
  cleaned_count: 6,
  dropped_count: 1,
  changed_count: 0,
  language_distribution: {},
  issues: {},
}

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
  spies.cleanData = vi.fn()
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

const cleanButton = () =>
  Array.from(document.querySelectorAll('button')).find((b) =>
    b.textContent?.includes('运行数据清洗'),
  )!

describe('Analysis 动作失败清旧结果并可重试（t241 A1，B 模式）', () => {
  it('二次失败时旧结果清空、错误面互斥且可重试，重试成功后结果回来', async () => {
    spies.cleanData.mockReset()
    spies.cleanData.mockResolvedValueOnce(CLEAN)
    const { container } = render(<Analysis />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    await pickFile(container, 'a.json')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))

    fireEvent.click(cleanButton())
    await waitFor(() => expect(document.body.textContent).toContain('原始 7'))

    // 第二次失败：结果绑定文件，旧标签必须消失，错误面必须出现
    // 先等忙态落定：loading 中的 antd 按钮会吞掉点击（第一次回执渲染可能早于 endAction 的渲染）
    await waitFor(() => expect(cleanButton().className).not.toContain('ant-btn-loading'))
    spies.cleanData.mockRejectedValueOnce({ response: { data: { detail: '清洗服务 503' } } })
    fireEvent.click(cleanButton())
    await waitFor(() => expect(spies.cleanData).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(document.body.textContent).toContain('数据清洗失败'))
    expect(document.body.textContent).toContain('清洗服务 503')
    expect(document.body.textContent).not.toContain('原始 7')

    // 重试：成功后错误面消失、结果回来
    spies.cleanData.mockResolvedValueOnce(CLEAN)
    fireEvent.click(
      Array.from(document.querySelectorAll('button')).find((b) =>
        /重\s*试/.test(b.textContent || ''),
      )!,
    )
    await waitFor(() => expect(document.body.textContent).toContain('原始 7'))
    expect(document.body.textContent).not.toContain('数据清洗失败')
    expect(spies.cleanData).toHaveBeenCalledTimes(3)
  })

  it('换文件时错误面一并清掉（身份变了不留旧错误）', async () => {
    spies.cleanData.mockReset()
    spies.cleanData.mockRejectedValueOnce({ response: { data: { detail: '清洗服务 503' } } })
    const { container } = render(<Analysis />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    await pickFile(container, 'a.json')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))

    fireEvent.click(cleanButton())
    await waitFor(() => expect(document.body.textContent).toContain('数据清洗失败'))

    await pickFile(container, 'b.jsonl')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('b.jsonl'))
    expect(document.body.textContent).not.toContain('数据清洗失败')
  })
})
