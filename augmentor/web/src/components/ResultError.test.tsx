// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t241 错误面的守卫：钉三件事——① 标题与后端 detail 都可见、detail 与标题相同时不重复渲染；
 * ② 传 onRetry 才有「重试」按钮、点它回调一次；③ 传 staleAt 才标「显示的是上次读数（时刻）」，
 * 不传不出现（首载失败时不许假装是旧读数）。
 */
import { describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen } from '@testing-library/react'
import ResultError from './ResultError'

describe('ResultError（t241 错误面）', () => {
  it('标题 + detail 渲染；detail 与标题相同则不重复', () => {
    const { rerender, container } = render(<ResultError title="加载失败" detail="后端 500" />)
    expect(screen.getByText('加载失败')).toBeInTheDocument()
    expect(screen.getByText('后端 500')).toBeInTheDocument()
    rerender(<ResultError title="加载失败" detail="加载失败" />)
    expect(container.textContent?.match(/加载失败/g)).toHaveLength(1)
  })

  it('传 onRetry 才有「重试」，点一次回调一次', () => {
    const onRetry = vi.fn()
    const { rerender } = render(<ResultError title="取数失败" />)
    expect(screen.queryByRole('button', { name: /重\s*试/ })).not.toBeInTheDocument()
    rerender(<ResultError title="取数失败" onRetry={onRetry} />)
    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    expect(onRetry).toHaveBeenCalledTimes(1)
  })

  it('只有传 staleAt 才标「显示的是上次读数（时刻）」', () => {
    const { rerender } = render(<ResultError title="刷新失败" />)
    expect(screen.queryByText(/显示的是上次读数/)).not.toBeInTheDocument()
    rerender(<ResultError title="刷新失败" staleAt={Date.UTC(2026, 11, 23, 2, 3, 4)} />)
    expect(screen.getByText(/显示的是上次读数（/)).toBeInTheDocument()
  })
})
