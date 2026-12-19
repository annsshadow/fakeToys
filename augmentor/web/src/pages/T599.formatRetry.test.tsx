// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t599 失败后可恢复性：Multimodal 格式清单加载失败
 *
 * 缺陷：getMultimodalFormats() 失败时只 message.error 一下，formats 保持 null，
 * 顶部 Alert 永久停在「正在加载支持的格式…」，页面内没有任何重试入口——
 * 用户只能整页刷新。这是「query 只 toast + 状态卡在 loading」的确定性不可恢复。
 * 同族已在 Analysis 页用 loadError + Alert 重试按钮修过，这里沿用同一口径。
 *
 * 两条用例：① 失败后给出可见错误 + 重试按钮、不再停在「正在加载」；
 * ② 点重试后成功加载出扩展名、错误态消失。旧代码没有重试按钮 ⇒ 必红。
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
  getMultimodalFormats: null as unknown as ReturnType<typeof vi.fn>,
  processMultimodal: null as unknown as ReturnType<typeof vi.fn>,
  scanMultimodal: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getMultimodalFormats = vi.fn()
  spies.processMultimodal = vi.fn()
  spies.scanMultimodal = vi.fn()
  return {
    ...actual,
    getMultimodalFormats: spies.getMultimodalFormats,
    processMultimodal: spies.processMultimodal,
    scanMultimodal: spies.scanMultimodal,
  }
})

import Multimodal from './Multimodal'

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

const formatsFailure = () =>
  Promise.reject({ response: { status: 500, data: { detail: '格式清单服务暂时不可用' } } })
const formatsOk = {
  image_extensions: ['.png', '.jpg'],
  audio_extensions: ['.wav'],
}

describe('T599 多模态格式清单加载失败后可恢复', () => {
  it('失败后给出可见错误与重试按钮，不再停在「正在加载」', async () => {
    spies.getMultimodalFormats.mockImplementationOnce(formatsFailure)
    render(<Multimodal />)

    // 旧代码：无重试按钮 ⇒ 这里超时变红（精确可证伪）
    // antd 6 默认给两字中文按钮插空格（「重试」渲染成「重 试」），用容错匹配。
    const retry = await screen.findByRole('button', { name: /重\s*试/ })
    expect(retry).toBeTruthy()
    expect(document.body.textContent).toContain('格式清单服务暂时不可用')
    expect(document.body.textContent).not.toContain('正在加载支持的格式')
  })

  it('点重试后成功加载出扩展名，错误态消失', async () => {
    spies.getMultimodalFormats
      .mockImplementationOnce(formatsFailure)
      .mockImplementationOnce(() => Promise.resolve(formatsOk))
    render(<Multimodal />)

    const retry = await screen.findByRole('button', { name: /重\s*试/ })
    fireEvent.click(retry)

    await waitFor(() => expect(document.body.textContent).toContain('支持图像格式：.png、.jpg'))
    expect(document.body.textContent).toContain('支持音频格式：.wav')
    expect(screen.queryByRole('button', { name: /重\s*试/ })).toBeNull()
  })
})
