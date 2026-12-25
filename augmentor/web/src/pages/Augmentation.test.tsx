// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Augmentation 页的渲染面（L107，A206）
 *
 * 数据增强页此前零组件测试。六条要点：① 未选输入文件就点「开始增强」得到
 * warning、不调服务层；② 选了文件后 startAugmentation 收到五个参数（输入/输出/
 * 三个开关）且默认输出名是 augmented_output.json；③ 加载文件列表失败有可见文案；
 * ④ 轮询拿到带 task_id 的进度后渲染任务详情（否则显示「暂无进行中的任务」）；
 * ⑤（L277）进度到终态那一拍之后定时器被关掉，再多跑十拍一次都不许多打；
 * ⑥（L277）停表之后第二次点「开始增强」把表重新起起来——改前⑤恒真、⑥靠泄漏侥幸。
 *
 * 轮询用 `setInterval(2s)`：进度用例用假定时器推进一拍，其余用例把 getProgress
 * 固定成 `{ status: 'no_checkpoint' }`（不带 task_id ⇒ 不进详情分支）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { Modal, message } from 'antd'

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
  startAugmentation: null as unknown as ReturnType<typeof vi.fn>,
  getProgress: null as unknown as ReturnType<typeof vi.fn>,
  getCheckpoints: null as unknown as ReturnType<typeof vi.fn>,
  deleteCheckpoint: null as unknown as ReturnType<typeof vi.fn>,
  getAugmentReport: null as unknown as ReturnType<typeof vi.fn>,
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  // A408：启动回执多带一格 `task_id`（这次运行的任务身份，客户端自己算不出来）
  spies.startAugmentation = vi.fn().mockResolvedValue({
    success: true,
    message: 'ok',
    task_id: 'task-default',
  })
  spies.getProgress = vi.fn().mockResolvedValue({ status: 'no_checkpoint' })
  spies.getCheckpoints = vi.fn().mockResolvedValue({ checkpoints: [] })
  spies.deleteCheckpoint = vi.fn().mockResolvedValue({ success: true, message: 'ok' })
  spies.getAugmentReport = vi.fn().mockResolvedValue({
    task_id: 't-report',
    input_file: 'seed.json',
    output_file: 'augmented_output.json',
    input_count: 10,
    output_count: 9,
    quality_check: true,
    dedup: true,
    parallel: false,
    vector_index: null,
    errors: [{ index: 3, error: 'ValueError' }],
    progress: null,
    memory_monitor: { rss_mb: 12 },
    // T199：质量闸可观测出口。这里刻意填非默认值，好让「渲染了真实值」与
    // 「渲染了默认值」在断言上分得开。
    quality_filtered_count: 4,
    quality_degraded: true,
    quality_degraded_dimensions: ['relevance'],
    quality_scoring_mode: 'partial_ngram',
  })
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'seed.json' }] })
  return {
    ...actual,
    startAugmentation: spies.startAugmentation,
    getProgress: spies.getProgress,
    getCheckpoints: spies.getCheckpoints,
    deleteCheckpoint: spies.deleteCheckpoint,
    getAugmentReport: spies.getAugmentReport,
    getDataFiles: spies.getDataFiles,
  }
})

import Augmentation from './Augmentation'

/**
 * t235：文件列表三态。6 页曾同为 `getDataFiles().then(setX).catch(toast)`：
 * 首载失败列表仍是 []（与真空不可区分）、真空无指引、没有 loading、终态刷新失败被吞。
 * 这一族逐页钉死四条约定，先 RED 再改页面。
 */
describe('Augmentation 文件列表三态（t235）', () => {
  beforeEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    spies.getCheckpoints.mockResolvedValue({ checkpoints: [] })
    spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })
  })

  // 文件级的 afterEach 只 clearAllMocks（不清实现）：本族设过的 reject / 永挂实现
  // 会漏给后面的用例，让它们的 Select 永远没有选项。按格显式复原（同文件既有约定）。
  afterEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
  })

  it('① 首载失败显示持久错误 Alert（带 detail）而不是空态；重试真的重新取数', async () => {
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'registry unreadable' } },
    })

    render(<Augmentation />)

    expect(await screen.findByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    expect(screen.queryByText(/还没有可增强的数据集/)).not.toBeInTheDocument()

    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'late.jsonl' }] })
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    // 重试成功 ⇒ 持久错误 Alert 消失（下拉选项只在展开时进 DOM，不在这里断言）
    await waitFor(() => expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument())
  })

  it('② 真空列表给出指引与刷新按钮', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [] })

    render(<Augmentation />)

    expect(await screen.findByText(/还没有可增强的数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('③ 挂起时既不显示空态也不显示错误', async () => {
    spies.getDataFiles.mockReturnValue(new Promise(() => {}))

    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    expect(screen.queryByText(/还没有可增强的数据集/)).not.toBeInTheDocument()
    expect(screen.queryByText('加载文件列表失败')).not.toBeInTheDocument()
  })

  it('④ 终态刷新文件列表失败不再被静默吞掉', async () => {
    vi.useFakeTimers()
    spies.getDataFiles.mockResolvedValueOnce({ files: [{ name: 'seed.json' }] })
    spies.getDataFiles.mockRejectedValue({
      response: { status: 500, data: { detail: 'refresh failed' } },
    })
    spies.getProgress.mockResolvedValue({
      task_id: 't-final',
      total_items: 1,
      processed_items: 1,
      failed_items: 0,
      progress: 1,
      progress_percent: '100%',
      elapsed_time: '0:00:01',
      remaining_time: '0:00:00',
      start_time: 's',
      last_update: 'u',
      avg_quality_score: 0.9,
    })

    render(<Augmentation />)
    await vi.advanceTimersByTimeAsync(2100)
    vi.useRealTimers()

    expect(
      await screen.findByText('refresh failed', undefined, { timeout: 10000 }),
    ).toBeInTheDocument()
  })
})

afterEach(() => {
  cleanup()
  Modal.destroyAll()
  message.destroy()
  vi.clearAllMocks()
  vi.useRealTimers()
})

describe('Augmentation 启动校验与负载', () => {
  beforeEach(() => {
    spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })
  })

  it('未选输入文件时点开始得到 warning，不调服务层', async () => {
    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))

    await waitFor(() => expect(document.body.textContent).toContain('请选择输入文件'))
    expect(spies.startAugmentation).not.toHaveBeenCalled()
  })

  it('选文件后 startAugmentation 收到六参数与默认输出名（异步引擎默认关）', async () => {
    const { container } = render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    // 直接驱动受控 Select：mousedown 打开后点选项（用 option 类精确定位，避免与
    // 选中态回显的同名节点冲突）
    fireEvent.mouseDown(container.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelector('.ant-select-item-option')!)

    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))

    await waitFor(() => expect(spies.startAugmentation).toHaveBeenCalledTimes(1))
    expect(spies.startAugmentation).toHaveBeenCalledWith(
      'seed.json',
      'augmented_output.json',
      true,
      true,
      true,
      false, // 异步引擎默认关
    )
  })

  // AU-P1：异步引擎的开关必须真的把第六个参数送出去。
  // 只断言「开关渲染出来了」是不够的 —— 那在参数没接线时同样成立。
  it('打开异步引擎后第六个参数为 true', async () => {
    const { container } = render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.mouseDown(container.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelector('.ant-select-item-option')!)

    const label = screen.getByText('异步引擎：')
    const toggle = label.parentElement!.querySelector('.ant-switch')!
    fireEvent.click(toggle)

    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))

    await waitFor(() => expect(spies.startAugmentation).toHaveBeenCalledTimes(1))
    expect(spies.startAugmentation).toHaveBeenCalledWith(
      'seed.json',
      'augmented_output.json',
      true,
      true,
      true,
      true,
    )
  })
})

describe('Augmentation 文件列表失败', () => {
  it('加载失败时看得见专属文案', async () => {
    spies.getDataFiles.mockRejectedValue(new Error('boom'))

    render(<Augmentation />)

    await waitFor(() => expect(document.body.textContent).toContain('加载文件列表失败'), {
      timeout: 10000,
    })
  })
})

describe('Augmentation 进度轮询', () => {
  it('轮询拿到带 task_id 的进度后渲染任务详情', async () => {
    vi.useFakeTimers()
    spies.getProgress.mockResolvedValue({
      task_id: 't-42',
      total_items: 10,
      processed_items: 4,
      failed_items: 1,
      progress: 0.4,
      progress_percent: '40.0%',
      elapsed_time: '0:00:12',
      remaining_time: '0:00:18',
      start_time: 's',
      last_update: 'u',
      avg_quality_score: 0.812,
    })

    render(<Augmentation />)
    // 推进一拍触发第一次 checkProgress，并放行其 await 链
    await vi.advanceTimersByTimeAsync(2100)
    vi.useRealTimers()

    await waitFor(() => expect(screen.getByText('t-42')).toBeInTheDocument())
    expect(screen.getByText('平均质量评分: 0.812')).toBeInTheDocument()
  })

  // A408：轮询必须点名**这次**的任务 —— 服务端递回的任务身份（客户端算不出来，
  // 因为它只知道送的文件名、不知道服务端解析后的路径）。不点名时后端走的是
  // 「当下谁的断点在跑」那种环境态读法，回执里的 task_id 可能是**别人那次**运行。
  it('启动后轮询点名服务端递回的任务身份（A408）', async () => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    spies.startAugmentation.mockResolvedValue({
      success: true,
      message: 'ok',
      task_id: 'task-abc123',
    })
    spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })

    const { container } = render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.mouseDown(container.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelector('.ant-select-item-option')!)
    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))

    await waitFor(() => expect(spies.getProgress).toHaveBeenCalledWith('task-abc123'), {
      timeout: 8000,
    })
  })
})

describe('Augmentation 轮询的停表与重启（L277）', () => {
  beforeEach(() => {
    // 上一条用例把 getDataFiles 设成了 reject，`clearAllMocks` 不清实现 —— 漏进来就没有
    // 文件可选，重启用例点不到「开始增强」。这一族跨用例的实现泄漏按格显式重设。
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    spies.startAugmentation.mockResolvedValue({ success: true, message: 'ok' })
  })

  const detail = (progress: number) => ({
    task_id: 't-9',
    total_items: 10,
    processed_items: Math.round(progress * 10),
    failed_items: 0,
    progress,
    progress_percent: `${Math.round(progress * 100)}%`,
    elapsed_time: '0:00:01',
    remaining_time: '0:00:02',
    start_time: 's',
    last_update: 'u',
    avg_quality_score: 0.7,
  })

  it('到终态那一拍之后不再打进度端点（改前它每 2 秒一直打）', async () => {
    vi.useFakeTimers()
    const sequence = [0.4, 0.6, 1]
    spies.getProgress.mockImplementation(async () => detail(sequence.shift() ?? 1))

    render(<Augmentation />)
    await vi.advanceTimersByTimeAsync(2100 * 3)

    expect(spies.getProgress).toHaveBeenCalledTimes(3)
    // 终态 toast 由 React 调度器在假定时器下渲染不出（实测 DOM 里没有「增强任务完成！」），
    // 所以这里判的是可控的那半：进度卡片停在终态、并且端点不再被戳。
    expect(document.body.textContent).toContain('增强进度100%')
    // 第 34 轮：终态必须刷新文件列表（挂载一次 + 终态一次）。
    expect(spies.getDataFiles).toHaveBeenCalledTimes(2)

    // 停表判据：再多跑 10 拍，一次都不许多打。改前 `checkProgress` 够不着定时器句柄，
    // 这十拍会原样变成十次请求，并且「增强任务完成！」每拍重发一次。
    await vi.advanceTimersByTimeAsync(2100 * 10)
    expect(spies.getProgress).toHaveBeenCalledTimes(3)
    vi.useRealTimers()
  })

  it('上一轮到终态停了表，第二次点「开始增强」把表重新起起来', async () => {
    spies.getProgress.mockResolvedValue(detail(1))

    const { container } = render(<Augmentation />)

    fireEvent.mouseDown(container.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelector('.ant-select-item-option')!)

    // 第一拍的 mock 就是 `progress: 1` ⇒ 立刻到终态、表被关掉
    await waitFor(() => expect(spies.getProgress).toHaveBeenCalled(), { timeout: 6000 })

    spies.getProgress.mockClear()
    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))
    await waitFor(() => expect(spies.startAugmentation).toHaveBeenCalledTimes(1))

    // 真定时器：轮询节奏是 2 秒一拍，所以这一等最长跨一拍
    await waitFor(() => expect(spies.getProgress).toHaveBeenCalled(), { timeout: 6000 })
  })

  it('启动成功后刷新断点列表（t462）', async () => {
    spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })
    spies.getCheckpoints.mockResolvedValue({ checkpoints: [] })

    const { container } = render(<Augmentation />)
    await waitFor(() => expect(spies.getCheckpoints).toHaveBeenCalledTimes(1))

    fireEvent.mouseDown(container.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelector('.ant-select-item-option')!)
    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))

    await waitFor(() => expect(spies.startAugmentation).toHaveBeenCalledTimes(1))
    // 改前只有挂载那一拉：启动后新断点已建，列表却停在旧读数。
    await waitFor(() => expect(spies.getCheckpoints).toHaveBeenCalledTimes(2))
  })

  it('终态带失败条数时提示失败而不是「完成」（无模型时空成功的出口）', async () => {
    vi.useFakeTimers()
    const warn = vi.spyOn(message, 'warning')
    const ok = vi.spyOn(message, 'success')
    // 无模型后端时后端每笔都失败：进度到 100% 但 failed_items > 0、产物为空。
    spies.getProgress.mockResolvedValue({ ...detail(1), failed_items: 3 })

    render(<Augmentation />)
    await vi.advanceTimersByTimeAsync(2100)

    expect(warn).toHaveBeenCalledWith(expect.stringContaining('3 条失败'))
    expect(ok).not.toHaveBeenCalled()
    vi.useRealTimers()
    warn.mockRestore()
    ok.mockRestore()
  })
})

describe('Augmentation 断点列表（L211 接线）', () => {
  it('挂载即拉断点并把每个断点 ID 渲成标签；刷新再拉一次', async () => {
    spies.getCheckpoints.mockResolvedValue({ checkpoints: ['ck-a', 'ck-b'] })

    render(<Augmentation />)

    await waitFor(() => expect(screen.getByText('ck-a')).toBeInTheDocument())
    expect(screen.getByText('ck-b')).toBeInTheDocument()
    expect(spies.getCheckpoints).toHaveBeenCalledTimes(1)

    // 刷新按钮在加载期间是 antd loading 态，onClick 会被吞掉；等它退出加载态再点，
    // 否则这条用例在快机器上必红（标签已渲染而 loading 尚未复位）。
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /刷新/ })).not.toHaveClass('ant-btn-loading'),
    )
    fireEvent.click(screen.getByRole('button', { name: /刷新/ }))
    await waitFor(() => expect(spies.getCheckpoints).toHaveBeenCalledTimes(2))
  })

  it('无断点时显示「暂无断点」而不是空卡片', async () => {
    // clearAllMocks 只清调用记录、不清 mockResolvedValue —— 上一用例设的
    // ['ck-a','ck-b'] 会漏进本用例，必须显式重设空清单
    spies.getCheckpoints.mockResolvedValue({ checkpoints: [] })

    render(<Augmentation />)

    await waitFor(() => expect(spies.getCheckpoints).toHaveBeenCalled())
    expect(await screen.findByText('暂无断点')).toBeInTheDocument()
  })

  it('首载失败显示错误面而不是「暂无断点」，重试成功后显示标签', async () => {
    // 用调用计数而不是 mockRejectedValueOnce：vitest 配置 retry:1，
    // 重跑同一支用例时 *Once 已被消耗，第二次会假绿成「无错误」。
    let calls = 0
    spies.getCheckpoints.mockImplementation(() => {
      calls += 1
      return calls === 1
        ? Promise.reject({ response: { data: { detail: 'checkpoint endpoint down' } } })
        : Promise.resolve({ checkpoints: ['ck-a'] })
    })

    render(<Augmentation />)

    expect(await screen.findByText('加载断点列表失败')).toBeInTheDocument()
    expect(screen.getByText(/checkpoint endpoint down/)).toBeInTheDocument()
    expect(screen.queryByText('暂无断点')).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /^重\s*试$/ }))

    expect(await screen.findByText('ck-a')).toBeInTheDocument()
    expect(screen.queryByText('加载断点列表失败')).not.toBeInTheDocument()
  })

  it('第 56 轮（R503）：点断点 Tag 关闭按钮 → 先弹二次确认，取消不删，确定才调删除接口并刷新列表', async () => {
    spies.getCheckpoints.mockResolvedValue({ checkpoints: ['ck-a', 'ck-b'] })
    spies.deleteCheckpoint.mockResolvedValue({ success: true, message: '断点已删除' })

    render(<Augmentation />)
    await waitFor(() => expect(screen.getByText('ck-a')).toBeInTheDocument())

    const closeAndConfirm = () => {
      const closeBtn = document
        .querySelectorAll('.ant-tag')[0]
        .querySelector('.ant-tag-close-icon') as HTMLElement
      fireEvent.click(closeBtn)
    }

    // R503：点关闭只弹确认框，删除接口此时不得被调用
    closeAndConfirm()
    await waitFor(() => expect(document.querySelector('.ant-modal-confirm')).toBeTruthy())
    expect(document.body.textContent).toContain('删除后该任务须从头重跑')
    expect(spies.deleteCheckpoint).not.toHaveBeenCalled()

    // 取消：删除接口仍不得被调用，断点仍在。antd 确认框是静态 DOM、关闭动画不卸载，
    // 主动 destroyAll 清理后再进入下一段，避免残留旧框干扰
    const cancelBtn = document.querySelectorAll('.ant-modal-confirm-btns button')[0] as HTMLElement
    // 页面测试直接渲染页面、不经过入口的 ConfigProvider，所以按钮文案既可能是
    // antd 默认英文，也可能是接入 zhCN 之后的中文：这里只钉「这是取消那只按钮」。
    expect(cancelBtn && cancelBtn.textContent).toMatch(/取消|Cancel/)
    fireEvent.click(cancelBtn)
    expect(spies.deleteCheckpoint).not.toHaveBeenCalled()
    expect(screen.getByText('ck-a')).toBeInTheDocument()
    Modal.destroyAll()

    // 再次点关闭 → 点确定才真正删除并刷新列表
    closeAndConfirm()
    await waitFor(() => expect(document.querySelector('.ant-modal-confirm')).toBeTruthy())
    const okBtn = document.querySelector('.ant-modal-confirm-btns .ant-btn-primary') as HTMLElement
    expect(okBtn && okBtn.textContent).toMatch(/确定|OK/)
    fireEvent.click(okBtn)

    await waitFor(() => expect(spies.deleteCheckpoint).toHaveBeenCalledWith('ck-a'))
    // 删除后刷新列表
    await waitFor(() => expect(spies.getCheckpoints.mock.calls.length).toBeGreaterThanOrEqual(2))
  })
})

describe('Augmentation 增强报告（L322）', () => {
  beforeEach(() => {
    // 上一族用例把 getDataFiles 设成了 reject / 空清单 —— 显式复位，免得漏进来
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    spies.getCheckpoints.mockResolvedValue({ checkpoints: [] })
    spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })
  })

  it('填了任务 ID 点「查看报告」→ 调报告端点并把回执逐格渲出来', async () => {
    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.change(screen.getByPlaceholderText('增强任务的任务 ID'), {
      target: { value: 't-report' },
    })
    fireEvent.click(screen.getByRole('button', { name: /查看报告/ }))

    await waitFor(() => expect(spies.getAugmentReport).toHaveBeenCalledWith('t-report'))
    expect(await screen.findByTestId('augment-report')).toBeInTheDocument()
    expect(document.body.textContent).toContain('seed.json')
    expect(document.body.textContent).toContain('10 → 9')
    expect(document.body.textContent).toContain('失败明细: 1 条')
  })

  it('报告带质量闸四键 → 模式翻中文、挡下条数与退化维度都上屏', async () => {
    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.change(screen.getByPlaceholderText('增强任务的任务 ID'), {
      target: { value: 't-report' },
    })
    fireEvent.click(screen.getByRole('button', { name: /查看报告/ }))
    await screen.findByTestId('augment-report')

    const text = document.body.textContent ?? ''
    // 英文枚举不上屏：玩家看到的是「部分 n-gram 近似」而不是 partial_ngram
    expect(text).toContain('部分 n-gram 近似')
    expect(text).not.toContain('partial_ngram')
    expect(text).toContain('挡下 4 条')
    expect(text).toContain('relevance')
  })

  it('未退化时不画「退化维度」那一截，避免空括弧', async () => {
    spies.getAugmentReport.mockResolvedValue({
      task_id: 't-report',
      input_file: 'seed.json',
      output_file: 'augmented_output.json',
      input_count: 10,
      output_count: 10,
      quality_check: true,
      dedup: true,
      parallel: false,
      vector_index: null,
      errors: [],
      progress: null,
      memory_monitor: { rss_mb: 12 },
      quality_filtered_count: 0,
      quality_degraded: false,
      quality_degraded_dimensions: [],
      quality_scoring_mode: 'model',
    })
    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.change(screen.getByPlaceholderText('增强任务的任务 ID'), {
      target: { value: 't-report' },
    })
    fireEvent.click(screen.getByRole('button', { name: /查看报告/ }))
    await screen.findByTestId('augment-report')

    const text = document.body.textContent ?? ''
    expect(text).toContain('模型打分')
    expect(text).toContain('挡下 0 条')
    expect(text).not.toContain('退化维度')
  })

  it('没填任务 ID 就点按钮 → 只给一句 warning，不调服务层', async () => {
    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.click(screen.getByRole('button', { name: /查看报告/ }))

    await waitFor(() => expect(document.body.textContent).toContain('请填写任务 ID'))
    expect(spies.getAugmentReport).not.toHaveBeenCalled()
  })

  it('读不到（404）时把那句判决透给用户，并清掉上一次那份', async () => {
    spies.getAugmentReport.mockRejectedValue({
      response: { status: 404, data: { detail: '报告不存在（任务未完成或由其它 worker 处理）' } },
    })

    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.change(screen.getByPlaceholderText('增强任务的任务 ID'), {
      target: { value: 't-ghost' },
    })
    fireEvent.click(screen.getByRole('button', { name: /查看报告/ }))

    await waitFor(() =>
      expect(document.body.textContent).toContain('报告不存在（任务未完成或由其它 worker 处理）'),
    )
    expect(screen.queryByTestId('augment-report')).not.toBeInTheDocument()
  })

  it('报告失败显示持久错误面而不是「暂无报告」，重试成功后渲出回执', async () => {
    // 调用计数而不是 *Once：vitest retry:1 会重跑用例，*Once 已被消耗会假绿。
    let calls = 0
    spies.getAugmentReport.mockImplementation(() => {
      calls += 1
      return calls === 1
        ? Promise.reject({ response: { data: { detail: 'report endpoint down' } } })
        : Promise.resolve({
            task_id: 't-report',
            input_file: 'seed.json',
            output_file: 'augmented_output.json',
            input_count: 10,
            output_count: 9,
            quality_check: true,
            dedup: true,
            parallel: false,
            vector_index: null,
            errors: [{ index: 3, error: 'ValueError' }],
            progress: null,
            memory_monitor: { rss_mb: 12 },
            quality_filtered_count: 4,
            quality_degraded: true,
            quality_degraded_dimensions: ['relevance'],
            quality_scoring_mode: 'partial_ngram',
          })
    })

    render(<Augmentation />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    fireEvent.change(screen.getByPlaceholderText('增强任务的任务 ID'), {
      target: { value: 't-retry' },
    })
    fireEvent.click(screen.getByRole('button', { name: /查看报告/ }))

    expect(await screen.findByText('读取增强报告失败')).toBeInTheDocument()
    expect(screen.getByText(/report endpoint down/)).toBeInTheDocument()
    expect(screen.queryByText('暂无报告')).not.toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /^重\s*试$/ }))

    expect(await screen.findByTestId('augment-report')).toBeInTheDocument()
    expect(screen.queryByText('读取增强报告失败')).not.toBeInTheDocument()
  })
})

describe('Augmentation 轮询收敛（第 33 轮）', () => {
  beforeEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    spies.startAugmentation.mockResolvedValue({ success: true, message: 'ok' })
  })

  it('没有任务时只打一次进度端点就停表（改前每 2 秒永远白打）', async () => {
    vi.useFakeTimers()
    spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })

    render(<Augmentation />)
    // 挂载拍（文件/断点）+ 第一拍进度（2s）
    await vi.advanceTimersByTimeAsync(2100)
    expect(spies.getProgress).toHaveBeenCalledTimes(1)

    // 再多跑 10 拍：表已关，一次都不许多打。
    await vi.advanceTimersByTimeAsync(2100 * 10)
    expect(spies.getProgress).toHaveBeenCalledTimes(1)
    vi.useRealTimers()
  })

  it('任务刚启动、断点还没建时不会被误关表（running 为真）', async () => {
    // 只 fake 轮询定时器：下拉/启动流程里的 waitFor 依赖真实 setTimeout，
    // 全 fake 会让它卡死（超时）。
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    // 前两拍：后台任务尚未创建断点（no_checkpoint）；之后出现 task_id。
    const sequence = [
      { status: 'no_checkpoint' },
      { status: 'no_checkpoint' },
      {
        task_id: 't-r',
        total_items: 10,
        processed_items: 1,
        failed_items: 0,
        progress: 0.1,
        progress_percent: '10%',
        elapsed_time: '0:00:01',
        remaining_time: '0:00:02',
        start_time: 's',
        last_update: 'u',
        avg_quality_score: 0.7,
      },
    ]
    spies.getProgress.mockImplementation(
      async () => sequence.shift() ?? { status: 'no_checkpoint' },
    )

    const { container } = render(<Augmentation />)
    // 选文件并点「开始增强」
    fireEvent.mouseDown(container.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelector('.ant-select-item-option')!)
    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))
    await waitFor(() => expect(spies.startAugmentation).toHaveBeenCalledTimes(1))

    spies.getProgress.mockClear()
    // 任务已启动（running=true）：即使前两拍还是 no_checkpoint，轮询也必须继续。
    await vi.advanceTimersByTimeAsync(2100 * 3)
    expect(spies.getProgress.mock.calls.length).toBeGreaterThanOrEqual(2)
    expect(document.body.textContent).toContain('增强进度10%')
    vi.useRealTimers()
  })

  it('轮询失败时进度面板标记读数已过期，重试恢复后标记消失（t426）', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    let calls = 0
    const detail = (processed: number) => ({
      task_id: 't-stale',
      total_items: 4,
      processed_items: processed,
      failed_items: 0,
      progress: 0.5,
      progress_percent: '50%',
      elapsed_time: '0:00:01',
      remaining_time: '0:00:01',
      start_time: 's',
      last_update: 'u',
    })
    // 调用计数而不是 *Once：vitest retry:1 会重跑用例，*Once 已被消耗会假绿。
    spies.getProgress.mockImplementation(async () => {
      calls += 1
      if (calls === 2) throw { response: { data: { detail: 'progress endpoint down' } } }
      return detail(calls)
    })

    render(<Augmentation />)
    await vi.advanceTimersByTimeAsync(2100)
    // 断言落在卡片内的读数上：antd 的 message 会挂在 document.body 上跨用例存活，
    // 用 body.textContent 会被上一条残留 toast 污染。
    await waitFor(() => expect(screen.getByText('已处理: 1')).toBeInTheDocument())

    // 第二拍失败：面板保留旧读数，但必须明示「这是旧读数」。
    await vi.advanceTimersByTimeAsync(2000)
    expect(await screen.findByText('进度轮询失败')).toBeInTheDocument()
    expect(screen.getAllByText(/progress endpoint down/).length).toBeGreaterThanOrEqual(1)
    expect(screen.getByText(/显示的是上次读数/)).toBeInTheDocument()

    // 失败后表已收，点错误面的「重试」一拍恢复 ⇒ 标记消失、读数更新。
    fireEvent.click(screen.getByRole('button', { name: /^重\s*试$/ }))
    await waitFor(() => expect(screen.queryByText('进度轮询失败')).not.toBeInTheDocument())
    expect(screen.getByText('已处理: 3')).toBeInTheDocument()
    vi.useRealTimers()
  })
})

/**
 * t622：2s 轮询的 in-flight 互斥与代际守卫。
 * getProgress 或终态 reloadFiles 慢于 2s 时，旧实现允许下一拍重叠执行：
 * 旧空/旧低进度响应可覆盖刚拿到的终态进度，终态 reloadFiles 也可能重复触发。
 */
describe('Augmentation 轮询 in-flight / seq 守卫（t622）', () => {
  const detail = (taskId: string, processed: number, progress: number) => ({
    task_id: taskId,
    total_items: 10,
    processed_items: processed,
    failed_items: 0,
    progress,
    progress_percent: `${Math.round(progress * 100)}%`,
    elapsed_time: '0:00:01',
    remaining_time: '0:00:01',
    start_time: 's',
    last_update: 'u',
  })

  beforeEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
    spies.getCheckpoints.mockResolvedValue({ checkpoints: [] })
    spies.startAugmentation.mockResolvedValue({ success: true, message: 'ok', task_id: 'task-1' })
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  it('① 首拍 getProgress 慢于 2s 时，后续拍不并发重入：只发一次请求', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    let resolveFirst!: (value: unknown) => void
    spies.getProgress.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveFirst = resolve
        }),
    )

    render(<Augmentation />)
    await vi.advanceTimersByTimeAsync(2100)
    expect(spies.getProgress).toHaveBeenCalledTimes(1)

    // 首拍仍在飞：再推进 3 拍，不允许并发打开第二个 getProgress。
    await vi.advanceTimersByTimeAsync(2100 * 3)
    expect(spies.getProgress).toHaveBeenCalledTimes(1)

    resolveFirst(detail('t-slow', 2, 0.2))
    await waitFor(() => expect(screen.getByText('已处理: 2')).toBeInTheDocument())
  })

  it('② 上一代慢响应后启动新任务：旧响应不得覆盖终态进度，终态只刷一次文件列表', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] })
    let resolveOld!: (value: unknown) => void
    spies.getProgress.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveOld = resolve
        }),
    )

    const { container } = render(<Augmentation />)
    // 2000ms：上一代慢拍先发出，此后才启动新任务。
    await vi.advanceTimersByTimeAsync(2100)
    // 挂载首拍在飞时选文件、先失败一次再成功启动新任务（推进代际）。
    fireEvent.mouseDown(container.querySelector('.ant-select')!)
    await waitFor(() =>
      expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument(),
    )
    fireEvent.click(document.querySelector('.ant-select-item-option')!)
    spies.startAugmentation.mockRejectedValueOnce({
      response: { status: 500, data: { detail: 'start failed' } },
    })
    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))
    await waitFor(() => expect(spies.startAugmentation).toHaveBeenCalledTimes(1))
    // 等失败回执把 running 放开，按钮才可再点。
    await waitFor(() => expect(screen.getByRole('button', { name: /开始增强/ })).not.toBeDisabled())
    fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))
    await waitFor(() => expect(spies.startAugmentation).toHaveBeenCalledTimes(2))

    // 新任务那一拍先到终态，刷新一次文件列表。
    spies.getProgress.mockResolvedValue(detail('t-new', 10, 1))
    const reloadBaseline = spies.getDataFiles.mock.calls.length
    // 4000ms：新任务拍到终态。
    await vi.advanceTimersByTimeAsync(2100)
    await waitFor(() => expect(screen.getByText('已处理: 10')).toBeInTheDocument())
    expect(spies.getDataFiles.mock.calls.length).toBe(reloadBaseline + 1)

    // 此时上一代慢响应才回来：不得覆盖终态，也不得再触发刷新。
    resolveOld(detail('t-old', 2, 0.2))
    await vi.advanceTimersByTimeAsync(2100 * 3)
    expect(screen.getByText('已处理: 10')).toBeInTheDocument()
    expect(screen.getByText('t-new')).toBeInTheDocument()
    expect(screen.queryByText('已处理: 2')).not.toBeInTheDocument()
    expect(spies.getDataFiles.mock.calls.length).toBe(reloadBaseline + 1)
  })
})
