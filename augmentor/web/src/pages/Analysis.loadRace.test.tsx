// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Analysis 切文件的异步竞态（t616）
 *
 * 存在理由：`loadAnalysis` 在 selectedFile 变化时重跑 analyzeData，但没有请求序号。
 * 快速从 a 切到 b 时，若 a 的响应晚于 b 到达，a 的旧结果会覆盖 b 的新结果 ——
 * 用户看到的是上一份数据集的分析读数（真缺陷，判据：旧响应覆盖新状态）。
 *
 * 证伪方式：让第一次 analyzeData('a.json') 返回一个可控挂起的 promise，第二次
 * analyzeData('b.jsonl') 立即 resolve；先让 b 落地（页面显示 b 的条目数），再 resolve a。
 * 旧实现里 a 的迟到响应把页面改回 a 的条目数（红）；加请求序号后 a 被丢弃（绿）。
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
}))

function analysisResult(total: number) {
  return {
    coverage_analysis: {},
    statistics: {
      total_items: total,
      avg_length: 5,
      min_length: 1,
      max_length: 9,
      unique_words: 3,
      top_words: {},
    },
    dedup_report: { original_count: 3, deduplicated_count: 3, removed_count: 0, removal_rate: 0 },
  }
}

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  spies.analyzeData = vi.fn()
  return { ...actual, getDataFiles: spies.getDataFiles, analyzeData: spies.analyzeData }
})

import Analysis from './Analysis'

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (reason?: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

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

function totalValue(): string {
  const card = Array.from(document.querySelectorAll('.ant-statistic')).find((el) =>
    el.querySelector('.ant-statistic-title')?.textContent?.includes('总数据量'),
  )
  return card?.querySelector('.ant-statistic-content-value')?.textContent ?? ''
}

describe('Analysis 切文件异步竞态（t616）', () => {
  it('旧文件的迟到分析响应不许覆盖新文件的结果', async () => {
    const slowA = deferred<ReturnType<typeof analysisResult>>()
    spies.analyzeData.mockImplementation((name: string) =>
      name === 'a.json' ? slowA.promise : Promise.resolve(analysisResult(222)),
    )

    const { container } = render(<Analysis />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())

    await pickFile(container, 'a.json')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))

    await pickFile(container, 'b.jsonl')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('b.jsonl'))
    // 新的 b 响应先落地，页面「总数据量」显示 b 的条目数 222
    await waitFor(() => expect(totalValue()).toBe('222'))

    // 旧文件 a 的响应迟到
    slowA.resolve(analysisResult(111))
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledTimes(2))

    // 给迟到的响应一个渲染节拍；旧实现会在这里把页面改回 a 的 111
    await new Promise((r) => setTimeout(r, 50))
    expect(totalValue()).toBe('222')
  })
})
