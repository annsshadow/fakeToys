// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * VersionTimeline 跨行回滚并发（t497，t495 复核列出的同形残留）
 *
 * 缺陷形状：`rollingBack` 是单个字符串，两行回滚同时在飞时，先回来的那只在
 * finally 里 `setRollingBack(null)`，把另一行的 loading 一起摘掉 ⇒ 按钮提前可点、
 * 可重复提交。Popconfirm 的「确定」不受行按钮 disabled 约束，所以并发窗口真实存在。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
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
  { version_id: 'v-3', label: '三版', description: '', created_at: 't3', item_count: 30 },
]

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('VersionTimeline 跨行回滚并发（忙态）', () => {
  it('两行同时在飞：先回的那只不许清掉另一行的 loading，也不许让它重复提交', async () => {
    let resolveV2!: (value: unknown) => void
    let resolveV3!: (value: unknown) => void
    spies.rollbackVersion
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            resolveV2 = resolve
          }),
      )
      .mockImplementationOnce(
        () =>
          new Promise((resolve) => {
            resolveV3 = resolve
          }),
      )

    render(<VersionTimeline versions={versions} />)
    const triggers = () => screen.getAllByRole('button', { name: /回滚到此版本/ })

    // 先打开两行的确认框（此刻都未 disabled），再依次确定：Popconfirm 的「确定」
    // 不受行按钮 disabled 约束，这正是并发窗口能打开的根本原因。
    fireEvent.click(triggers()[0])
    await screen.findAllByRole('button', { name: /^回\s*滚$/ })
    fireEvent.click(triggers()[1])
    const confirms = await screen.findAllByRole('button', { name: /^回\s*滚$/ })
    expect(confirms.length).toBe(2)

    // v-2 先确定、v-3 后确定：两只请求同时在飞。
    fireEvent.click(confirms[0])
    await waitFor(() => expect(spies.rollbackVersion).toHaveBeenCalledWith('v-2'))
    const afterV2 = await screen.findAllByRole('button', { name: /^回\s*滚$/ })
    fireEvent.click(afterV2[afterV2.length - 1])
    await waitFor(() => expect(spies.rollbackVersion).toHaveBeenCalledWith('v-3'))

    // v-3 先回 ⇒ 旧实现 setRollingBack(null)，v-2 的按钮被提前摘掉 loading。
    await act(async () => {
      resolveV3({})
    })

    // v-2 仍在飞：按钮必须还带 loading（旧实现已被清掉 ⇒ 精确红）。
    await waitFor(() => expect(triggers()[0].className).toContain('ant-btn-loading'))
    // 再点也不能发出第二次 v-2 请求。
    fireEvent.click(triggers()[0])
    const reConfirms = screen.queryAllByRole('button', { name: /^回\s*滚$/ })
    if (reConfirms.length > 0) fireEvent.click(reConfirms[reConfirms.length - 1])
    await act(async () => {
      resolveV2({})
    })
    expect(spies.rollbackVersion).toHaveBeenCalledTimes(2)
  })
})
