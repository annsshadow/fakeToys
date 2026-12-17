// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 翻译卡的「出厂未启用」禁用态（T149）
 *
 * 存在理由：`multilingual.enabled` 出厂是 false，后端对 `/api/dataset/translate`
 * 直接回 400「翻译路径未启用」。按钮此前没有预先的禁用态，用户点了才知道不可用。
 * 前端能从 `GET /api/config` 的 multilingual 节读到这个标志（L327 起整节只读回显），
 * 因此这里钉三件事：
 *
 * ① 明确读到 false ⇒ 翻译按钮 disabled，并显示可读的原因与开启办法；
 * ② 读到 true ⇒ 原有闸照旧（未勾计费确认仍 disabled，勾上后可点）；
 * ③ 读失败 / 字段缺失 ⇒ **不拦**（让后端判），不能因为辅助信息读不到就误伤正常路径。
 *
 * 证伪方式：旧实现没有这一档，第 ① 条实测红（按钮可点）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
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

const fx = vi.hoisted(() => ({
  spies: {
    getConfig: null as unknown as ReturnType<typeof vi.fn>,
    getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
    loadData: null as unknown as ReturnType<typeof vi.fn>,
    translateDataset: null as unknown as ReturnType<typeof vi.fn>,
  },
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getConfig = vi.fn()
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'a.json' }] })
  fx.spies.loadData = vi.fn().mockResolvedValue({ items: [], indices: [], total: 0 })
  fx.spies.translateDataset = vi.fn()
  return {
    ...actual,
    getConfig: fx.spies.getConfig,
    getDataFiles: fx.spies.getDataFiles,
    loadData: fx.spies.loadData,
    translateDataset: fx.spies.translateDataset,
  }
})

import DataManagement from './DataManagement'

const { spies } = fx

const button = () => screen.getByRole('button', { name: /翻译并落盘/ })
const ack = () => fireEvent.click(screen.getByRole('checkbox', { name: /按 token 计费/ }))

async function waitFiles(container: HTMLElement) {
  await waitFor(
    () => expect((container.querySelector('select') as HTMLSelectElement)?.value).toBe('a.json'),
    { timeout: 10000 },
  )
}

beforeEach(() => {
  spies.getConfig.mockReset()
})

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('翻译卡的未启用禁用态', () => {
  it('multilingual.enabled=false：按钮禁用并说明开启办法', async () => {
    spies.getConfig.mockResolvedValue({ multilingual: { enabled: false } })
    const { container } = render(<DataManagement />)
    await waitFiles(container)
    await waitFor(() => expect(button()).toBeDisabled())

    ack()
    // 计费确认不是充分条件：功能没启用就仍然点不了
    expect(button()).toBeDisabled()
    expect(document.body.textContent).toContain('多语言功能未启用')
    expect(document.body.textContent).toContain('config.yaml 的 multilingual.enabled')
  })

  it('multilingual.enabled=true：既有闸照旧，勾上确认后可点', async () => {
    spies.getConfig.mockResolvedValue({ multilingual: { enabled: true } })
    const { container } = render(<DataManagement />)
    await waitFiles(container)
    await waitFor(() => expect(spies.getConfig).toHaveBeenCalled())

    expect(button()).toBeDisabled()
    ack()
    expect(button()).toBeEnabled()
    expect(document.body.textContent).not.toContain('多语言功能未启用')
  })

  it('读配置失败：不拦（交给后端判），勾上确认后可点', async () => {
    spies.getConfig.mockRejectedValue(new Error('boom'))
    const { container } = render(<DataManagement />)
    await waitFiles(container)

    ack()
    await waitFor(() => expect(button()).toBeEnabled())
  })
})
