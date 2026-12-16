// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * VersionTimeline 的回滚确认与执行态（t33，t29 审计第 1 条）
 *
 * 修前：点「回滚到此版本」直接调服务层——无确认、无 loading。
 * 修后：先弹 Popconfirm（写明目标版本与不可撤销），确认才发请求；请求未回时按钮 loading。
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
  rollbackVersion: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.rollbackVersion = vi.fn()
  return { ...actual, rollbackVersion: spies.rollbackVersion }
})

import VersionTimeline from './VersionTimeline'

const versions = [
  { version_id: 'v-2', label: '次版', description: '', created_at: 't2', item_count: 20 },
]

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('VersionTimeline 回滚', () => {
  it('单击只弹确认不发请求，确认后才调服务层', async () => {
    spies.rollbackVersion.mockResolvedValue({})
    render(<VersionTimeline versions={versions} />)

    fireEvent.click(screen.getByRole('button', { name: /回滚到此版本/ }))
    expect(spies.rollbackVersion).not.toHaveBeenCalled()

    expect(await screen.findByText('回滚到 v-2？')).toBeInTheDocument()
    expect(screen.getByText('回滚会用该版本覆盖当前数据，不可撤销。')).toBeInTheDocument()
    // antd 会给两个汉字之间插空格（「回 滚」），用正则绕开这层排版细节
    fireEvent.click(screen.getByRole('button', { name: /^回\s*滚$/ }))
    await waitFor(() => expect(spies.rollbackVersion).toHaveBeenCalledWith('v-2'))
  })

  it('请求未回时按钮 loading，且只发一次', async () => {
    let resolve!: (value: unknown) => void
    spies.rollbackVersion.mockReturnValue(
      new Promise((r) => {
        resolve = r
      }),
    )
    render(<VersionTimeline versions={versions} />)

    fireEvent.click(screen.getByRole('button', { name: /回滚到此版本/ }))
    fireEvent.click(await screen.findByRole('button', { name: /^回\s*滚$/ }))

    const trigger = screen.getByRole('button', { name: /回滚到此版本/ })
    await waitFor(() => expect(trigger.className).toContain('ant-btn-loading'))
    expect(spies.rollbackVersion).toHaveBeenCalledTimes(1)

    resolve({})
    await waitFor(() => expect(trigger.className).not.toContain('ant-btn-loading'))
  })
})
