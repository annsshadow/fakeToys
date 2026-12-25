// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `Analysis` 11 动作的文件代际守卫（t651-1 / t666）
 *
 * 存在理由：切文件时 `handleFileChange` 只清了当前结果/错误面/retryRef，却没有作废已发出的
 * 动作请求。在 a.json 上点「运行数据清洗」（慢）后立即切到 b.jsonl，迟到的 a 回执会把
 * a 的清洗结果写进 b 页；迟到的失败会弹 a 的错误并留下一只指向 a 参数的重试闭包。
 * 11 个动作（clean/benchmark/visualize/profile/evaluate/search/semantic/stats/features/
 * compare/impact）同属这一族，均以 fileGenRef 守成功/失败两路。
 *
 * 证伪方式：deferred promise 在 a 上挂起，切到 b 后再 resolve/reject；旧实现下 b 页出现 a
 * 的结果或错误面与重试（红），修好后过期响应被丢弃（绿）。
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

vi.mock('echarts-for-react/lib/core', () => ({ default: () => <div data-testid="echarts-stub" /> }))

const spies = vi.hoisted(() => ({
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  analyzeData: null as unknown as ReturnType<typeof vi.fn>,
  cleanData: null as unknown as ReturnType<typeof vi.fn>,
  runBenchmark: null as unknown as ReturnType<typeof vi.fn>,
  visualizeData: null as unknown as ReturnType<typeof vi.fn>,
  languageProfile: null as unknown as ReturnType<typeof vi.fn>,
  evaluateDataset: null as unknown as ReturnType<typeof vi.fn>,
  searchDataset: null as unknown as ReturnType<typeof vi.fn>,
  semanticSearch: null as unknown as ReturnType<typeof vi.fn>,
  datasetStats: null as unknown as ReturnType<typeof vi.fn>,
  detectFeatures: null as unknown as ReturnType<typeof vi.fn>,
  compareDatasets: null as unknown as ReturnType<typeof vi.fn>,
  assessImpact: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  const analysisFixture = {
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
  }
  spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  spies.analyzeData = vi.fn().mockResolvedValue(analysisFixture)
  spies.cleanData = vi.fn()
  spies.runBenchmark = vi.fn()
  spies.visualizeData = vi.fn()
  spies.languageProfile = vi.fn()
  spies.evaluateDataset = vi.fn()
  spies.searchDataset = vi.fn()
  spies.semanticSearch = vi.fn()
  spies.datasetStats = vi.fn()
  spies.detectFeatures = vi.fn()
  spies.compareDatasets = vi.fn()
  spies.assessImpact = vi.fn()
  return {
    ...actual,
    getDataFiles: spies.getDataFiles,
    analyzeData: spies.analyzeData,
    cleanData: spies.cleanData,
    runBenchmark: spies.runBenchmark,
    visualizeData: spies.visualizeData,
    languageProfile: spies.languageProfile,
    evaluateDataset: spies.evaluateDataset,
    searchDataset: spies.searchDataset,
    semanticSearch: spies.semanticSearch,
    datasetStats: spies.datasetStats,
    detectFeatures: spies.detectFeatures,
    compareDatasets: spies.compareDatasets,
    assessImpact: spies.assessImpact,
  }
})

import Analysis from './Analysis'

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
  spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  spies.analyzeData.mockResolvedValue({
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

const visibleDropdowns = () =>
  Array.from(document.querySelectorAll('.ant-select-dropdown')).filter(
    (el) =>
      !el.classList.contains('ant-select-dropdown-hidden') &&
      !Array.from(el.classList).some((c) => c.endsWith('-leave') || c.endsWith('-leave-active')),
  )

async function pickFromVisibleDropdown(label: string) {
  await waitFor(() => {
    const last = visibleDropdowns()[visibleDropdowns().length - 1]
    expect(
      Array.from(last?.querySelectorAll('.ant-select-item-option') ?? []).some(
        (el) => el.textContent === label,
      ),
    ).toBe(true)
  })
  const all = visibleDropdowns()
  const last = all[all.length - 1]
  const option = Array.from(last.querySelectorAll('.ant-select-item-option')).find(
    (el) => el.textContent === label,
  )!
  fireEvent.click(option)
}

async function pickFile(container: HTMLElement, label: string) {
  await waitDropdownsClosed()
  fireEvent.mouseDown(container.querySelector('.ant-select')!)
  await pickFromVisibleDropdown(label)
}

async function pickSelectByPlaceholder(container: HTMLElement, placeholder: string, label: string) {
  const selects = Array.from(container.querySelectorAll('.ant-select'))
  const select =
    placeholder === '选择参照集'
      ? selects.find(
          (s) =>
            s.classList.contains('ant-select-single') &&
            s.querySelector('.ant-select-content')?.getAttribute('title') === '',
        )
      : selects.find(
          (s) => s.querySelector('.ant-select-placeholder')?.textContent === placeholder,
        )
  if (!select) throw new Error(`缺少 Select：${placeholder}`)
  await waitDropdownsClosed()
  fireEvent.mouseDown(select.querySelector('.ant-select-selector') || select.querySelector('.ant-select-content') || select)
  await pickFromVisibleDropdown(label)
}

const button = (text: string) =>
  Array.from(document.querySelectorAll('button')).find((b) => b.textContent?.includes(text))!

async function waitDropdownsClosed() {
  await waitFor(() => expect(visibleDropdowns().length).toBe(0), { timeout: 2000 })
}

const CLEAN = {
  original_count: 77,
  cleaned_count: 70,
  dropped_count: 7,
  changed_count: 0,
  language_distribution: {},
  issues: {},
}

describe('Analysis 切文件后旧动作响应作废（t666）', () => {
  it('a 上挂起的 cleanData 成功后回执不得写进 b 页', async () => {
    const d = deferred<typeof CLEAN>()
    spies.cleanData.mockReturnValue(d.promise)
    const { container } = render(<Analysis />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    await pickFile(container, 'a.json')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))

    fireEvent.click(button('运行数据清洗'))
    await waitFor(() => expect(spies.cleanData).toHaveBeenCalledWith('a.json'))

    await pickFile(container, 'b.jsonl')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('b.jsonl'))
    d.resolve(CLEAN)

    await waitFor(() => expect(button('运行数据清洗').className).not.toContain('ant-btn-loading'))
    expect(document.body.textContent).not.toContain('原始 77')
    expect(document.body.textContent).not.toContain('数据清洗失败')
    expect(document.body.textContent).not.toMatch(/重\s*试/)
  })

  it('a 上挂起的 cleanData 失败后不得在 b 页弹 a 错误或留重试闭包', async () => {
    const d = deferred<typeof CLEAN>()
    spies.cleanData.mockReturnValue(d.promise)
    const { container } = render(<Analysis />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    await pickFile(container, 'a.json')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))

    fireEvent.click(button('运行数据清洗'))
    await waitFor(() => expect(spies.cleanData).toHaveBeenCalledWith('a.json'))

    await pickFile(container, 'b.jsonl')
    await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('b.jsonl'))
    d.reject({ response: { data: { detail: 'a 文件清洗 503' } } })

    await waitFor(() => expect(button('运行数据清洗').className).not.toContain('ant-btn-loading'))
    expect(document.body.textContent).not.toContain('数据清洗失败')
    expect(document.body.textContent).not.toContain('a 文件清洗 503')
    expect(document.body.textContent).not.toMatch(/重\s*试/)
  })
})

const ACTIONS: {
  name: string
  button: string
  spy: () => ReturnType<typeof vi.fn>
  success: unknown
  marker: string
  errorTitle: string
  setup?: (container: HTMLElement) => void | Promise<void>
}[] = [
  {
    name: 'clean',
    button: '运行数据清洗',
    spy: () => spies.cleanData,
    success: CLEAN,
    marker: '原始 77',
    errorTitle: '数据清洗失败',
  },
  {
    name: 'benchmark',
    button: '运行质量基准',
    spy: () => spies.runBenchmark,
    success: {
      sample_count: 50,
      metrics: { stale_metric: 0.7321 },
      all_metrics: {},
      threshold: 0.6,
      timestamp: 't',
    },
    marker: 'stale_metric',
    errorTitle: '基准测试失败',
  },
  {
    name: 'visualize',
    button: '生成图表文件',
    spy: () => spies.visualizeData,
    success: { charts: { stale_chart: 'visualizations/stale.png' } },
    marker: 'visualizations/stale.png',
    errorTitle: '图表生成失败',
  },
  {
    name: 'profile',
    button: '运行语言画像',
    spy: () => spies.languageProfile,
    success: {
      total_items: 77,
      supported_langs: ['zh'],
      default_target_lang: 'en',
      outside_supported: [],
      distribution: {},
      ratios: {},
    },
    marker: '共 77 条',
    errorTitle: '语言画像失败',
  },
  {
    name: 'evaluate',
    button: '运行批量评估',
    spy: () => spies.evaluateDataset,
    success: { sample_count: 77, metrics: {} },
    marker: '对齐样本数 77',
    errorTitle: '批量评估失败',
    setup: (container) => pickSelectByPlaceholder(container, '选择参照集', 'a.json'),
  },
  {
    name: 'search',
    button: '运行检索',
    spy: () => spies.searchDataset,
    success: {
      total_matches: 77,
      items: [],
      method: 'exact',
      query_time_ms: 1,
      fuzzy_threshold: null,
      ngram_n: null,
      matches_before_filters: null,
      highlights: [],
    },
    marker: '命中 77 条',
    errorTitle: '内容检索失败',
    setup: (container) => {
      fireEvent.change(container.querySelector('input[placeholder="检索词"]')!, {
        target: { value: '向量' },
      })
    },
  },
  {
    name: 'semantic',
    button: '运行语义检索',
    spy: () => spies.semanticSearch,
    success: {
      total: 77,
      backend: 'stale-backend',
      dimension: 8,
      collection: 'c',
      results: [],
    },
    marker: 'stale-backend',
    errorTitle: '语义检索失败',
    setup: (container) => {
      fireEvent.change(container.querySelector('input[placeholder="查询文本"]')!, {
        target: { value: '向量' },
      })
    },
  },
  {
    name: 'stats',
    button: '运行字段统计',
    spy: () => spies.datasetStats,
    success: {
      dataset_name: 'stale_stats.jsonl',
      total_items: 77,
      field_statistics: {},
      quality_metrics: {},
      content_statistics: {},
      summary: '',
    },
    marker: 'stale_stats.jsonl',
    errorTitle: '字段统计失败',
  },
  {
    name: 'features',
    button: '运行特征普查',
    spy: () => spies.detectFeatures,
    success: {
      total_items: 77,
      field_features: [],
      sparse_fields: [],
      intent_distribution: {},
    },
    marker: '无稀疏字段',
    errorTitle: '特征普查失败',
  },
  {
    name: 'compare',
    button: '运行双集对比',
    spy: () => spies.compareDatasets,
    success: {
      winner: 'a',
      quality_comparison: { quality_a: {}, quality_b: {}, quality_diff: {} },
      overlap_comparison: { field_comparisons: {} },
    },
    marker: '本次匹配键：',
    errorTitle: '双集对比失败',
    setup: (container) => pickSelectByPlaceholder(container, 'B 侧数据集', 'a.json'),
  },
  {
    name: 'impact',
    button: '运行影响评估',
    spy: () => spies.assessImpact,
    success: {
      beneficial: true,
      gains: {},
      before: { total_items: 1 },
      after: { total_items: 2 },
    },
    marker: '判为有增益',
    errorTitle: '影响评估失败',
    setup: (container) => pickSelectByPlaceholder(container, '增强后数据集', 'a.json'),
  },
]

describe('Analysis 11 动作过期响应均丢弃（t666）', () => {
  for (const action of ACTIONS) {
    it(`${action.name}：切文件后迟到的失败不弹旧文件错误、不留旧重试`, async () => {
      const d = deferred<unknown>()
      action.spy().mockReturnValue(d.promise)
      const { container } = render(<Analysis />)
      await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
      await pickFile(container, 'a.json')
      await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))
      await screen.findByText('总数据量')
      if (action.setup) await action.setup(container)
      await waitDropdownsClosed()

      fireEvent.click(button(action.button))
      await waitFor(() => expect(action.spy()).toHaveBeenCalled())

      await pickFile(container, 'b.jsonl')
      await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('b.jsonl'))
      const staleDetail = `stale-${action.name}-detail-9527`
      d.reject({ response: { data: { detail: staleDetail } } })
      await waitFor(() =>
        expect(button(action.button).className).not.toContain('ant-btn-loading'),
      )

      expect(document.body.textContent).not.toContain(action.errorTitle)
      expect(document.body.textContent).not.toContain(staleDetail)
      expect(document.body.textContent).not.toMatch(/重\s*试/)
    })
  }

  // 成功路径按集合型 setState 的代表性动作抽检；clean 的独立两例已覆盖 success/failure。
  for (const name of ['benchmark', 'profile', 'impact']) {
    const action = ACTIONS.find((a) => a.name === name)!
    it(`${action.name}：切文件后迟到的成功不把旧文件结果写进 b 页`, async () => {
      const d = deferred<unknown>()
      action.spy().mockReturnValue(d.promise)
      const { container } = render(<Analysis />)
      await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
      await pickFile(container, 'a.json')
      await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('a.json'))
      await screen.findByText('总数据量')
      if (action.setup) await action.setup(container)
      await waitDropdownsClosed()

      fireEvent.click(button(action.button))
      await waitFor(() => expect(action.spy()).toHaveBeenCalled())

      await pickFile(container, 'b.jsonl')
      await waitFor(() => expect(spies.analyzeData).toHaveBeenCalledWith('b.jsonl'))
      d.resolve(action.success)
      await waitFor(() =>
        expect(button(action.button).className).not.toContain('ant-btn-loading'),
      )

      expect(document.body.textContent).not.toContain(action.marker)
      expect(document.body.textContent).not.toContain(action.errorTitle)
    })
  }
})
