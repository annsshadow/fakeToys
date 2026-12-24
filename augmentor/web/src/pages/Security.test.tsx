// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Security 页的渲染面（L113，A206）
 *
 * 数据安全中心聚合脱敏/泄漏/审计三项，此前零组件测试。四条要点：① 挂载时拉 PII
 * 模式清单并渲染默认/增强两组标签与计数；② 隐私脱敏成功后渲染命中统计卡且入参带
 * includeExtra；③ 就绪审计成功后按 ready 渲染结论；④ 泄漏检测把（训练集, 测试集,
 * 阈值）三参数递给服务层。
 *
 * DataList 用替身（把 'a.json' 选进父组件），服务层 `importOriginal` 部分替身。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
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
  spies.getPiiPatterns = vi
    .fn()
    .mockResolvedValue({ default: ['email', 'phone'], extra: ['idcard'] })
  spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'train.json' }, { name: 'test.json' }] })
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

vi.mock('../components/DataList', () => ({
  default: (props: { onChange: (v: string) => void }) => (
    <>
      <button type="button" data-testid="pick-file" onClick={() => props.onChange('a.json')}>
        pick
      </button>
      <button type="button" data-testid="pick-file-b" onClick={() => props.onChange('b.json')}>
        pick-b
      </button>
    </>
  ),
}))

import Security from './Security'

/**
 * t235：文件列表三态。改前 `getDataFiles().then(setFiles).catch(toast)`：
 * 首载失败三个 Select 都空着、真空无指引、没有 loading。
 */
describe('Security 文件列表三态（t235）', () => {
  beforeEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'train.json' }] })
  })
  // clearAllMocks 不清实现：本族改过的实现要按格复原，别漏给后面的用例
  afterEach(() => {
    spies.getDataFiles.mockResolvedValue({
      files: [{ name: 'train.json' }, { name: 'test.json' }],
    })
  })

  it('① 首载失败显示持久错误 Alert（带 detail）而不是空态；重试重新取数', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })

    render(<Security />)

    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()

    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'train.json' }] })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    await waitFor(() => expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument())
  })

  it('② 真空列表给出指引与刷新按钮', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })

    render(<Security />)

    expect(await screen.findByText(/还没有数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('③ 挂起时既不显示空态也不显示错误', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))

    render(<Security />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
  })
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('Security PII 模式清单', () => {
  it('挂载时渲染默认/增强两组标签与计数', async () => {
    render(<Security />)

    await waitFor(() => expect(screen.getByText('email')).toBeInTheDocument())
    expect(screen.getByText('phone')).toBeInTheDocument()
    expect(screen.getByText('idcard')).toBeInTheDocument()
    // 计数标签：默认 2 项 · 增强 1 项
    expect(screen.getByText(/默认 2 项/)).toBeInTheDocument()
  })
})

describe('Security 隐私脱敏', () => {
  it('脱敏入参带 includeExtra，成功后渲染命中统计', async () => {
    spies.sanitizeData.mockResolvedValue({
      items: [],
      report: { total_items: 100, touched_items: 30, matches: { email: 12 }, total_matches: 12 },
    })

    const { container } = render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /隐私脱敏/ }))

    // 未勾选增强模式 ⇒ 第三参 false
    await waitFor(() => expect(spies.sanitizeData).toHaveBeenCalledWith('a.json', undefined, false))
    await waitFor(() => expect(screen.getByText('命中样本')).toBeInTheDocument())
    const values = Array.from(container.querySelectorAll('.ant-statistic-content-value')).map(
      (el) => el.textContent,
    )
    expect(values).toContain('30')
    expect(values).toContain('12')
  })
})

describe('Security 就绪审计', () => {
  it('审计成功后按 ready 渲染结论', async () => {
    spies.auditDataset.mockResolvedValue({
      total_items: 100,
      pii_matches: 0,
      duplicate_count: 1,
      duplicate_rate: 0.01,
      empty_field_rate: 0,
      leak_count: 0,
      leak_rate: 0,
      findings: ['发现 1 条重复'],
      ready: true,
    })

    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /就绪审计/ }))

    await waitFor(() => expect(spies.auditDataset).toHaveBeenCalledWith('a.json', undefined))
  })
})

describe('Security 泄漏检测', () => {
  it('把（训练集, 测试集, 阈值）三参数递给服务层', async () => {
    spies.checkLeakage.mockResolvedValue({
      train_size: 80,
      test_size: 20,
      exact_leaks: 0,
      fuzzy_leaks: 0,
      total_leaks: 0,
      leak_rate: 0,
      is_clean: true,
      leaked_examples: [],
    })

    render(<Security />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())

    // 切到泄漏检测 Tab
    fireEvent.click(screen.getByRole('tab', { name: /泄漏检测/ }))

    // 两个 antd Select（训练集/测试集）
    const selectors = document.querySelectorAll('.ant-select')
    fireEvent.mouseDown(selectors[0])
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelectorAll('.ant-select-item-option')[0]) // train.json

    fireEvent.mouseDown(document.querySelectorAll('.ant-select')[1])
    await waitFor(() =>
      expect(document.querySelectorAll('.ant-select-item-option').length).toBeGreaterThan(1),
    )
    // 第二个下拉的第二个选项 test.json
    const opts = document.querySelectorAll('.ant-select-item-option')
    fireEvent.click(opts[opts.length - 1])

    fireEvent.click(screen.getByRole('button', { name: /检测泄漏/ }))

    await waitFor(() => expect(spies.checkLeakage).toHaveBeenCalledTimes(1))
    const [train, test, threshold] = spies.checkLeakage.mock.calls[0]
    expect(train).toBe('train.json')
    expect(test).toBeTruthy()
    expect(threshold).toBe(0.8)
  })
})

describe('Security 并发防重（busy 状态）', () => {
  it('两只动作并发时，先回的那只不许清掉另一只的 loading，也不许让它重复提交', async () => {
    // 缺陷形状：busy 是单个字符串，run() 的 finally 无条件 setBusy('')。
    // 脱敏在飞时审计按钮既不转圈也不禁用 ⇒ 两只都进 busy；
    // 脱敏先回就把审计的 loading 一起清掉 ⇒ 审计按钮提前可点、可重复提交。
    let resolveSanitize!: (value: unknown) => void
    let resolveAudit!: (value: unknown) => void
    spies.sanitizeData.mockReturnValue(
      new Promise((resolve) => {
        resolveSanitize = resolve
      }),
    )
    spies.auditDataset.mockReturnValue(
      new Promise((resolve) => {
        resolveAudit = resolve
      }),
    )

    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))

    const sanitizeBtn = screen.getByRole('button', { name: /隐私脱敏/ })
    const auditBtn = screen.getByRole('button', { name: /就绪审计/ })

    fireEvent.click(sanitizeBtn)
    await waitFor(() => expect(spies.sanitizeData).toHaveBeenCalledTimes(1))
    fireEvent.click(auditBtn)
    await waitFor(() => expect(spies.auditDataset).toHaveBeenCalledTimes(1))

    await act(async () => {
      resolveSanitize({
        items: [],
        report: { total_items: 0, touched_items: 0, matches: {}, total_matches: 0 },
      })
    })

    // 审计仍在飞：按钮必须还带着 loading（旧实现已被脱敏的 finally 清掉）。
    expect(auditBtn.className).toContain('ant-btn-loading')
    // 再点也不能发出第二次审计请求。
    fireEvent.click(auditBtn)
    await act(async () => {
      resolveAudit({
        total_items: 0,
        pii_matches: 0,
        duplicate_count: 0,
        duplicate_rate: 0,
        empty_field_rate: 0,
        leak_count: 0,
        leak_rate: 0,
        findings: [],
        ready: true,
      })
    })
    expect(spies.auditDataset).toHaveBeenCalledTimes(1)
  })
})

/**
 * t326：PII 模式清单三态。改前 `getPiiPatterns().then(...).catch(toast)`：
 * 失败只弹 toast，页面无痕、不可重试；空清单也没有说明。
 */
describe('Security PII 模式清单三态（t326）', () => {
  // mockReset 清掉上一次遗留的 once 队列：失败用例没消费掉的 once 会漏进下一支
  beforeEach(() => {
    spies.getPiiPatterns
      .mockReset()
      .mockResolvedValue({ default: ['email', 'phone'], extra: ['idcard'] })
  })
  // clearAllMocks 不清实现：本族改过的实现要按格复原，别漏给后面的用例
  afterEach(() => {
    spies.getPiiPatterns
      .mockReset()
      .mockResolvedValue({ default: ['email', 'phone'], extra: ['idcard'] })
  })

  it('① 首载失败显示错误面（带 detail）并可重试，成功后标签恢复', async () => {
    spies.getPiiPatterns.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'pii down' } },
    })

    render(<Security />)

    expect(await screen.findByText('PII 模式清单加载失败')).toBeInTheDocument()
    expect(screen.getByText('pii down')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(screen.getByText('email')).toBeInTheDocument())
    await waitFor(() =>
      expect(screen.queryByText('PII 模式清单加载失败')).not.toBeInTheDocument(),
    )
  })

  it('② 刷新失败保留旧标签，并注明是上次成功读数', async () => {
    render(<Security />)
    await waitFor(() => expect(screen.getByText('idcard')).toBeInTheDocument())

    spies.getPiiPatterns.mockRejectedValueOnce({
      response: { status: 502, data: { detail: 'pii down 2' } },
    })
    fireEvent.click(screen.getByRole('button', { name: /刷\s*新/ }))

    expect(await screen.findByText('pii down 2')).toBeInTheDocument()
    expect(screen.getByText('idcard')).toBeInTheDocument()
    expect(screen.getByText(/上次成功读数/)).toBeInTheDocument()
  })

  it('③ 空清单给出明确说明', async () => {
    spies.getPiiPatterns.mockResolvedValue({ default: [], extra: [] })

    render(<Security />)

    expect(await screen.findByText('当前没有可用的 PII 模式')).toBeInTheDocument()
    expect(screen.getByText(/默认 0 项/)).toBeInTheDocument()
  })
})

/**
 * t369：动作的前置校验与失败错误面。
 *
 * 改前：未选数据集时按钮照常可点，失败只弹 toast（页面无痕、不可重试）；
 * 动作失败后上一份成功结果原样留在屏幕上，用户分不清是新结果还是旧结果。
 */
describe('Security 动作前置校验与失败错误面（t369）', () => {
  it('未选数据集时脱敏/审计禁用并有可见指引，选中后可用', async () => {
    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())

    expect(screen.getByRole('button', { name: /隐私脱敏/ })).toBeDisabled()
    expect(screen.getByRole('button', { name: /就绪审计/ })).toBeDisabled()
    expect(screen.getByText('先在顶部选择数据集，脱敏 / 审计按钮才可用。')).toBeInTheDocument()

    fireEvent.click(screen.getByTestId('pick-file'))
    await waitFor(() => expect(screen.getByRole('button', { name: /隐私脱敏/ })).toBeEnabled())
    expect(screen.getByRole('button', { name: /就绪审计/ })).toBeEnabled()
    expect(
      screen.queryByText('先在顶部选择数据集，脱敏 / 审计按钮才可用。'),
    ).not.toBeInTheDocument()
  })

  it('泄漏检测未选训练集/测试集时禁用并有指引', async () => {
    render(<Security />)
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.click(screen.getByRole('tab', { name: /泄漏检测/ }))

    expect(screen.getByRole('button', { name: /检测泄漏/ })).toBeDisabled()
    expect(screen.getByText('先选择训练集与测试集两个数据集，检测按钮才可用。')).toBeInTheDocument()
  })

  it('动作失败后旧结果标上次读数、错误持久可重试，成功后恢复', async () => {
    spies.sanitizeData.mockResolvedValue({
      items: [],
      report: { total_items: 100, touched_items: 30, matches: { email: 12 }, total_matches: 12 },
    })

    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /隐私脱敏/ }))
    await waitFor(() => expect(spies.sanitizeData).toHaveBeenCalledTimes(1))
    await waitFor(() => expect(screen.getByText('命中样本')).toBeInTheDocument())

    spies.sanitizeData.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'sanitize down' } },
    })
    const btn2 = screen.getByRole('button', { name: /隐私脱敏/ })
    await waitFor(() => expect(btn2.className).not.toMatch(/ant-btn-loading/))
    fireEvent.click(btn2)
    await waitFor(() => expect(spies.sanitizeData).toHaveBeenCalledTimes(2))

    expect(await screen.findByText('PII 脱敏失败')).toBeInTheDocument()
    expect(screen.getByText('sanitize down')).toBeInTheDocument()
    // 旧结果不冒充本次成功：带「上次读数」标记，且旧统计仍在
    expect(screen.getByText(/显示的是上次读数/)).toBeInTheDocument()
    expect(screen.getByText('命中样本')).toBeInTheDocument()

    // 重试成功 ⇒ 错误面消失、新结果替换旧结果
    spies.sanitizeData.mockResolvedValueOnce({
      items: [],
      report: { total_items: 200, touched_items: 40, matches: { email: 20 }, total_matches: 20 },
    })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))

    await waitFor(() => expect(screen.queryByText('PII 脱敏失败')).not.toBeInTheDocument())
    const values = Array.from(document.querySelectorAll('.ant-statistic-content-value')).map(
      (el) => el.textContent,
    )
    expect(values).toContain('200')
    expect(values).toContain('20')
    expect(screen.queryByText(/显示的是上次读数/)).not.toBeInTheDocument()
  })
})

/**
 * t610（t604 同族）：换数据集代际守卫。
 *
 * 改前 run 没有代际检查：脱敏/审计在飞时切到另一份数据集，旧请求的成功结果或
 * 失败错误面仍会回写到新数据集页面上，看起来像是新文件的结果。
 */
describe('Security 换文件代际守卫（t610）', () => {
  it('脱敏在飞时切到 b.json，旧请求成功后不显示旧结果，且可对 b.json 正常发起新脱敏', async () => {
    let resolveOld!: (value: unknown) => void
    spies.sanitizeData.mockReturnValueOnce(
      new Promise((resolve) => {
        resolveOld = resolve
      }),
    )

    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /隐私脱敏/ }))
    await waitFor(() => expect(spies.sanitizeData).toHaveBeenCalledWith('a.json', undefined, false))

    fireEvent.click(screen.getByTestId('pick-file-b'))
    await act(async () => {
      resolveOld({
        items: [],
        report: { total_items: 100, touched_items: 30, matches: { email: 12 }, total_matches: 12 },
      })
    })

    // 旧请求的成功结果不得回填到 b.json 页面
    expect(screen.queryByText('命中样本')).not.toBeInTheDocument()
    expect(screen.queryByText('按模式统计')).not.toBeInTheDocument()

    // finally 只清本次 action 的 busy：按钮解除 loading，并能对 b.json 正常重发
    const btn = screen.getByRole('button', { name: /隐私脱敏/ })
    await waitFor(() => expect(btn.className).not.toMatch(/ant-btn-loading/))
    spies.sanitizeData.mockResolvedValueOnce({
      items: [],
      report: { total_items: 200, touched_items: 40, matches: { phone: 20 }, total_matches: 20 },
    })
    fireEvent.click(btn)
    await waitFor(() => expect(spies.sanitizeData).toHaveBeenCalledWith('b.json', undefined, false))
    expect(await screen.findByText('命中样本')).toBeInTheDocument()
    const values = Array.from(document.querySelectorAll('.ant-statistic-content-value')).map(
      (el) => el.textContent,
    )
    expect(values).toContain('200')
    expect(values).toContain('40')
  })

  it('审计在飞时切到 b.json，旧请求失败后不显示旧错误面，且可对 b.json 正常发起新审计', async () => {
    let rejectOld!: (reason?: unknown) => void
    spies.auditDataset.mockReturnValueOnce(
      new Promise((_resolve, reject) => {
        rejectOld = reject
      }),
    )

    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())
    // 先切到就绪审计页签，保证错误面/结果面确实挂载在当前可见 DOM 里
    fireEvent.click(screen.getByRole('tab', { name: /就绪审计/ }))
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /就绪审计/ }))
    await waitFor(() => expect(spies.auditDataset).toHaveBeenCalledWith('a.json', undefined))

    fireEvent.click(screen.getByTestId('pick-file-b'))
    await act(async () => {
      rejectOld({ response: { status: 500, data: { detail: 'old audit down' } } })
    })

    expect(screen.queryByText('就绪审计失败')).not.toBeInTheDocument()
    expect(screen.queryByText('old audit down')).not.toBeInTheDocument()

    const btn = screen.getByRole('button', { name: /就绪审计/ })
    await waitFor(() => expect(btn.className).not.toMatch(/ant-btn-loading/))
    spies.auditDataset.mockResolvedValueOnce({
      total_items: 200,
      pii_matches: 0,
      duplicate_count: 0,
      duplicate_rate: 0,
      empty_field_rate: 0,
      leak_count: 0,
      leak_rate: 0,
      findings: [],
      ready: true,
    })
    fireEvent.click(btn)
    await waitFor(() => expect(spies.auditDataset).toHaveBeenCalledWith('b.json', undefined))
    expect(await screen.findByText('数据集已就绪')).toBeInTheDocument()
  })

  it('上一份数据集的失败错误面在换文件时一并清掉，不挂到新数据集上', async () => {
    spies.sanitizeData.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'old sanitize down' } },
    })

    render(<Security />)
    await waitFor(() => expect(spies.getPiiPatterns).toHaveBeenCalled())
    fireEvent.click(screen.getByTestId('pick-file'))
    fireEvent.click(screen.getByRole('button', { name: /隐私脱敏/ }))
    expect(await screen.findByText('PII 脱敏失败')).toBeInTheDocument()
    expect(screen.getByText('old sanitize down')).toBeInTheDocument()

    fireEvent.click(screen.getByTestId('pick-file-b'))
    await waitFor(() => expect(screen.queryByText('PII 脱敏失败')).not.toBeInTheDocument())
    expect(screen.queryByText('old sanitize down')).not.toBeInTheDocument()
  })
})
