// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `AugmentForm` 的进度轮询收表（T139）
 *
 * 存在理由：仪表盘这张「快速增强」卡每 5 秒无条件打一次 `GET /api/augment/progress`，
 * 任务结束之后照打不误，页面挂着就一直打（Augmentation 页在 L277 已按同一口径修过：
 * 终态收表、无任务也收表，并把「每 2 秒重发一次完成提示」一并收掉）。这里钉的是本组件
 * 的那一份：
 *
 * ① 进度到终态（`progress >= 1`）之后不再打端点；
 * ② 后端答「没有任务在跑」（`{status: 'no_checkpoint'}`）且本地没有刚启动的任务时收表。
 *
 * 证伪方式：旧实现是空依赖的 `setInterval`，推进几拍之后调用次数持续增长（红）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, render, screen, waitFor } from '@testing-library/react'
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
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  getProgress: null as unknown as ReturnType<typeof vi.fn>,
  startAugmentation: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [] })
  spies.getProgress = vi.fn()
  spies.startAugmentation = vi.fn()
  return {
    ...actual,
    getDataFiles: spies.getDataFiles,
    getProgress: spies.getProgress,
    startAugmentation: spies.startAugmentation,
  }
})

import AugmentForm from './AugmentForm'

const DONE = {
  task_id: 't-1',
  total_items: 2,
  processed_items: 2,
  failed_items: 0,
  progress: 1,
  progress_percent: '100%',
  elapsed_time: '0:00:01',
  remaining_time: '0:00:00',
  start_time: 's',
  last_update: 'u',
  avg_quality_score: 0.5,
}

beforeEach(() => {
  spies.getProgress.mockReset()
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.restoreAllMocks()
})

describe('AugmentForm 进度轮询收表', () => {
  it('任务到终态之后不再打进度端点', async () => {
    vi.useFakeTimers()
    spies.getProgress.mockResolvedValue(DONE)
    render(<AugmentForm />)

    await vi.advanceTimersByTimeAsync(5100)
    // advanceTimersByTimeAsync 会顺带冲干净微任务，不必再 waitFor（假定时器下 waitFor 自己会卡住）
    expect(spies.getProgress).toHaveBeenCalledTimes(1)

    // 终态之后多跑十拍：旧实现会原样变成十次请求
    await vi.advanceTimersByTimeAsync(5000 * 10)
    expect(spies.getProgress).toHaveBeenCalledTimes(1)
    vi.useRealTimers()
  })

  it('没有任务在跑时也收表，而不是每 5 秒白打一次', async () => {
    vi.useFakeTimers()
    spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })
    render(<AugmentForm />)

    await vi.advanceTimersByTimeAsync(5100)
    expect(spies.getProgress).toHaveBeenCalledTimes(1)

    await vi.advanceTimersByTimeAsync(5000 * 10)
    expect(spies.getProgress).toHaveBeenCalledTimes(1)
    vi.useRealTimers()
  })
})

describe('AugmentForm 轮询失败不静默（t518）', () => {
  it('进度端点失败时透出服务端原因，同一段故障只提示一次', async () => {
    vi.useFakeTimers()
    const errorSpy = vi.spyOn(message, 'error')
    spies.getProgress.mockRejectedValue({
      response: { status: 500, data: { detail: '进度服务炸了' } },
    })
    render(<AugmentForm />)

    await vi.advanceTimersByTimeAsync(5100)
    expect(errorSpy).toHaveBeenCalledTimes(1)
    expect(String(errorSpy.mock.calls[0][0])).toContain('进度服务炸了')

    // 同一段故障会每 5 秒重试，但不许刷屏：四拍仍然只有一条提示
    await vi.advanceTimersByTimeAsync(5000 * 3)
    expect(errorSpy).toHaveBeenCalledTimes(1)
    vi.useRealTimers()
  })
})

describe('AugmentForm 终态进度不再冒充进行中（T144）', () => {
  it('任务完成后显示「上次任务已完成」，不再写「当前进度」', async () => {
    vi.useFakeTimers()
    spies.getProgress.mockResolvedValue(DONE)
    render(<AugmentForm />)

    await vi.advanceTimersByTimeAsync(5100)
    vi.useRealTimers()

    // 旧实现只按 task_id 在不在判别，终态也照样写「当前进度 100%」⇒ 用户以为还在跑
    await waitFor(() => expect(document.body.textContent).toContain('上次任务已完成'))
    expect(document.body.textContent).not.toContain('当前进度')
    // 读数仍保留（条数与失败数），只是换了状态语气
    expect(document.body.textContent).toContain('已处理 2 / 2 条')
  })

  it('任务进行中仍是「当前进度」', async () => {
    vi.useFakeTimers()
    spies.getProgress.mockResolvedValue({ ...DONE, progress: 0.5, progress_percent: '50.0%' })
    render(<AugmentForm />)

    await vi.advanceTimersByTimeAsync(5100)
    vi.useRealTimers()

    await waitFor(() => expect(document.body.textContent).toContain('当前进度 50.0%'))
    expect(document.body.textContent).not.toContain('上次任务已完成')
  })
})

describe('AugmentForm 轮询失败过期标记与重试（t467）', () => {
  it('连续失败只提示一次，保留上次读数、显示错误面并可重试恢复', async () => {
    vi.useFakeTimers()
    const errorSpy = vi.spyOn(message, 'error')
    const RUNNING = { ...DONE, progress: 0.5, progress_percent: '50.0%' }
    spies.getProgress
      .mockResolvedValueOnce(RUNNING)
      .mockRejectedValueOnce({ response: { status: 500, data: { detail: '进度服务炸了' } } })
      .mockRejectedValueOnce({ response: { status: 500, data: { detail: '进度服务炸了' } } })
      .mockResolvedValue(DONE)
    render(<AugmentForm />)

    await act(async () => {
      await vi.advanceTimersByTimeAsync(5100)
    })
    expect(spies.getProgress).toHaveBeenCalledTimes(1)
    expect(document.body.textContent).toContain('当前进度 50.0%')

    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000)
    })
    expect(document.body.textContent).toContain('当前进度 50.0%')
    expect(document.body.textContent).toContain('进度轮询失败')
    expect(document.body.textContent).toContain('显示的是上次读数')
    expect(document.body.textContent).toContain('进度服务炸了')
    expect(errorSpy).toHaveBeenCalledTimes(1)

    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000)
    })
    expect(errorSpy).toHaveBeenCalledTimes(1)

    const retry = Array.from(document.querySelectorAll('button')).find(
      (b) => b.textContent?.replace(/\s/g, '') === '重试',
    )
    expect(retry).toBeTruthy()
    await act(async () => {
      retry!.click()
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(document.body.textContent).not.toContain('进度轮询失败')
    expect(document.body.textContent).not.toContain('显示的是上次读数')
    expect(document.body.textContent).toContain('上次任务已完成')
    vi.useRealTimers()
  })
})

describe('AugmentForm 模型不可用引导', () => {
  it('modelAvailable=false 时显示配置指引并禁用提交', () => {
    render(<AugmentForm modelAvailable={false} />)

    expect(document.body.textContent).toContain('当前没有可用的模型后端')
    expect(document.body.textContent).toContain('config.yaml')
    expect(screen.getByRole('button', { name: /启动增强任务/ })).toBeDisabled()
    expect(screen.getByRole('link', { name: /前往配置管理/ })).toHaveAttribute('href', '/settings')
  })

  it('modelAvailable=true 时不显示警告且提交按钮可用', () => {
    render(<AugmentForm modelAvailable={true} />)

    expect(document.body.textContent).not.toContain('当前没有可用的模型后端')
    expect(screen.getByRole('button', { name: /启动增强任务/ })).toBeEnabled()
  })
})
