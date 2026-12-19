// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * T569 表单 label 关联契约（组件测试，RTL getByLabelText）。
 *
 * 创建版本 Modal 的「版本标签」「版本描述」两个输入框：可见 <label> 与控件之间
 * 无 htmlFor/id 关联、无包裹、无 aria-labelledby，控件仅靠 placeholder 取可访问名。
 * 结果：可见标签「版本标签」与可访问名「例如: v1.0」完全无关（WCAG 2.5.3
 * Label in Name），语音控制用户说「版本标签」定位不到输入框。
 *
 * 修复：label 加 htmlFor、控件加同名 id，使 getByLabelText 按标准 label 关联命中。
 * 不碰 R582 已守卫的 3 个 select（aria-label 计数恰 3）与 R578 已守卫的 Augmentation。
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
  getVersions: null as unknown as ReturnType<typeof vi.fn>,
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  getVersionHistory: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getVersions = vi.fn().mockResolvedValue({ versions: [] })
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'seed.json' }] })
  spies.getVersionHistory = vi.fn().mockResolvedValue({ history: [] })
  return {
    ...actual,
    getVersions: spies.getVersions,
    getDataFiles: spies.getDataFiles,
    getVersionHistory: spies.getVersionHistory,
    createVersion: vi.fn().mockResolvedValue({ success: true }),
    deleteVersion: vi.fn().mockResolvedValue({ success: true }),
    rollbackVersion: vi.fn().mockResolvedValue({ success: true }),
    diffVersions: vi.fn().mockResolvedValue({}),
    getVersion: vi.fn().mockResolvedValue({}),
    getVersionData: vi.fn().mockResolvedValue({ items: [] }),
  }
})

import Versions from './Versions'

async function openCreateModal() {
  render(<Versions />)
  await waitFor(() => expect(spies.getVersions).toHaveBeenCalled())
  fireEvent.click(screen.getByRole('button', { name: /创建版本/ }))
  await screen.findByRole('dialog')
}

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('T569 创建版本 Modal 表单 label 关联', () => {
  it('核心1：「版本标签」可见 label 关联到输入框（getByLabelText 命中）', async () => {
    await openCreateModal()
    const input = screen.getByLabelText(/版本标签/)
    expect(input).toBeInTheDocument()
    expect(input.tagName.toLowerCase()).toBe('input')
  })

  it('核心2：「版本描述」可见 label 关联到文本域（getByLabelText 命中）', async () => {
    await openCreateModal()
    const input = screen.getByLabelText(/版本描述/)
    expect(input).toBeInTheDocument()
    expect(input.tagName.toLowerCase()).toBe('textarea')
  })

  it('核心3：label 关联的输入框可正常写入（不破坏受控 state）', async () => {
    await openCreateModal()
    const labelInput = screen.getByLabelText(/版本标签/) as HTMLInputElement
    const descInput = screen.getByLabelText(/版本描述/) as HTMLInputElement
    fireEvent.change(labelInput, { target: { value: 'v9' } })
    fireEvent.change(descInput, { target: { value: 'desc9' } })
    // 受控组件：change 后值应更新，证明加 htmlFor/id 未破坏 onChange/value 绑定
    expect(labelInput.value).toBe('v9')
    expect(descInput.value).toBe('desc9')
  })
})
