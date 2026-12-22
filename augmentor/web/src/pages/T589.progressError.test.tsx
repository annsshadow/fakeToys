// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * T589：增强进度轮询失败必须可见（错误可见性，不是 a11y）
 *
 * 确定性缺陷：Augmentation.tsx 的 `checkProgress` catch（:167-171）在运行中
 * `getProgress` 失败时完全静默 —— 没有 message、没有日志、polling 不收、界面停在
 * 上一次读数，用户会以为任务还在正常跑。同功能的 AugmentForm.tsx（:70-75）早已用
 * `pollErrorShownRef` + `message.error(apiErrorDetail(...))` 解决了**同一段轮询**的
 * 故障可见性，唯独这一页漏了。本文件把那条成熟模式锁成三条可证伪断言：
 *  ① 失败时后端 detail 文案可见（旧代码 catch 空 → 必红）；
 *  ② 运行中连续失败只提示一次（去重，别把页面淹掉）；
 *  ③ 成功一拍后再次失败会重新提示（去重窗口可恢复）。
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
  spies.startAugmentation = vi.fn().mockResolvedValue({
    success: true,
    message: 'ok',
    task_id: 'task-t589',
  })
  spies.getProgress = vi.fn().mockResolvedValue({ status: 'no_checkpoint' })
  spies.getCheckpoints = vi.fn().mockResolvedValue({ checkpoints: [] })
  spies.deleteCheckpoint = vi.fn().mockResolvedValue({ success: true, message: 'ok' })
  spies.getAugmentReport = vi.fn().mockResolvedValue({})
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

/** 后端写进 detail 的那句判决 —— 必须原样透给用户，不能被吞成「失败」 */
const progressFailure = () => ({
  response: { status: 500, data: { detail: '进度服务暂时不可用' } },
})

/** 选文件 + 点「开始增强」，让 running=true（运行中失败不会收表，才能测去重） */
const startTask = async (container: HTMLElement) => {
  fireEvent.mouseDown(container.querySelector('.ant-select')!)
  await waitFor(() => expect(document.querySelector('.ant-select-item-option')).toBeInTheDocument())
  fireEvent.click(document.querySelector('.ant-select-item-option')!)
  fireEvent.click(screen.getByRole('button', { name: /开始增强/ }))
}

beforeEach(() => {
  // clearAllMocks 不清实现 —— 跨用例显式重设，杜绝上一条的 mockRejectedValue 漏进来。
  spies.getDataFiles.mockResolvedValue({ files: [{ name: 'seed.json' }] })
  spies.getCheckpoints.mockResolvedValue({ checkpoints: [] })
  spies.startAugmentation.mockResolvedValue({
    success: true,
    message: 'ok',
    task_id: 'task-t589',
  })
  spies.getProgress.mockResolvedValue({ status: 'no_checkpoint' })
})

afterEach(() => {
  cleanup()
  Modal.destroyAll()
  message.destroy()
  vi.clearAllMocks()
  vi.restoreAllMocks()
})

describe('T589 增强进度轮询失败可见', () => {
  it('① 失败时后端 detail 文案可见（旧代码 catch 静默，必红）', async () => {
    const err = vi.spyOn(message, 'error')
    spies.getProgress.mockRejectedValue(progressFailure())

    render(<Augmentation />)
    await waitFor(
      () => expect(err).toHaveBeenCalledWith(expect.stringContaining('进度服务暂时不可用')),
      { timeout: 8000 },
    )
  })

  it('② 运行中连续失败只提示一次（去重，不刷屏）', async () => {
    const err = vi.spyOn(message, 'error')
    const { container } = render(<Augmentation />)
    // 挂载首拍先成功，把去重窗口归零；再切失败并启动任务。
    await waitFor(() => expect(spies.getProgress).toHaveBeenCalled())
    spies.getProgress.mockRejectedValue(progressFailure())

    await startTask(container)
    // 运行中失败不收表 ⇒ 至少两拍；但提示只应出现一次。
    await waitFor(() => expect(spies.getProgress).toHaveBeenCalledTimes(2), { timeout: 9000 })
    expect(err).toHaveBeenCalledWith(expect.stringContaining('进度服务暂时不可用'))
    expect(err).toHaveBeenCalledTimes(1)
  })

  it('③ 成功一拍后再次失败会重新提示（去重窗口可恢复）', async () => {
    const err = vi.spyOn(message, 'error')
    const { container } = render(<Augmentation />)
    await waitFor(() => expect(spies.getProgress).toHaveBeenCalled())

    // 启动后：失败 → 成功（重置去重窗口）→ 再失败，应当提示两次。
    spies.getProgress
      .mockRejectedValueOnce(progressFailure())
      .mockResolvedValueOnce({ status: 'no_checkpoint' })
      .mockRejectedValue(progressFailure())
    await startTask(container)

    await waitFor(() => expect(err).toHaveBeenCalledTimes(2), { timeout: 12000 })
  })
})
