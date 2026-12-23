// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * FileOptionsStatus 的三态渲染（t235）
 *
 * ① 失败 → 持久错误 Alert（带 detail 与重试），不得同时显示空态指引；
 * ② 真空 → 指引 + 刷新；
 * ③ 挂起 → 两者都不显示（不能先闪一下空态或错误）；
 * 成功且非空 → 什么都不显示（不打扰正常路径）。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import FileOptionsStatus from './FileOptionsStatus'

afterEach(cleanup)

describe('FileOptionsStatus 三态', () => {
  it('③ 挂起时既不显示空态也不显示错误', () => {
    const { container } = render(
      <FileOptionsStatus loading error={null} empty onReload={() => {}} />,
    )
    expect(container.textContent).toBe('')
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()
  })

  it('① 失败时显示持久错误 Alert 与 detail，重试按钮真的回调', () => {
    const onReload = vi.fn()
    render(
      <FileOptionsStatus
        loading={false}
        error="registry unreadable"
        empty
        onReload={onReload}
      />,
    )
    expect(screen.getByText('加载文件列表失败')).toBeInTheDocument()
    expect(screen.getByText('registry unreadable')).toBeInTheDocument()
    // 失败时不许同时出现空态指引：[] 不能冒充「没有数据集」
    expect(screen.queryByText(/还没有数据集/)).not.toBeInTheDocument()
    // antd 会在两个汉字之间自动插空格（「重 试」），按正则取
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    expect(onReload).toHaveBeenCalledTimes(1)
  })

  it('② 真空列表显示指引与刷新按钮', () => {
    const onReload = vi.fn()
    render(<FileOptionsStatus loading={false} error={null} empty onReload={onReload} />)
    expect(screen.getByText(/还没有数据集/)).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: '刷新列表' }))
    expect(onReload).toHaveBeenCalledTimes(1)
  })

  it('成功且非空时什么都不显示', () => {
    const { container } = render(
      <FileOptionsStatus loading={false} error={null} empty={false} onReload={() => {}} />,
    )
    expect(container.textContent).toBe('')
  })
})
