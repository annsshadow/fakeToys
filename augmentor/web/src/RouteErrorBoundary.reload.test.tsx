// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 错误边界「重试」= 整页重载（t121）
 *
 * 存在理由：lazy chunk 拉取失败时 React.lazy 会把 rejection 缓存在模块级，
 * 旧的「清 error + 重挂载」拿到的还是同一份失败结果，重试永远无效（t114 审计）。
 * 整页重载是唯一能重新发起 chunk 请求的动作。
 *
 * 证伪方式：把 reloadPage 替身成 spy，点「重试」后断言被调用；旧实现只重挂载，
 * spy 零调用（红）。jsdom 的 location 不可替身，所以重载动作独立在 lib/reloadPage.ts。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'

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

const reloadSpy = vi.hoisted(() => vi.fn())
vi.mock('./lib/reloadPage', () => ({ reloadPage: reloadSpy }))

import RouteErrorBoundary from './RouteErrorBoundary'

afterEach(() => {
  cleanup()
  reloadSpy.mockClear()
})

function Boom(): never {
  throw new Error('boom: chunk load failed')
}

describe('RouteErrorBoundary 重试（t121）', () => {
  it('点「重试」走整页重载，而不是只重挂载注定失败的 lazy 子树', () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    render(
      <MemoryRouter>
        <RouteErrorBoundary>
          <Boom />
        </RouteErrorBoundary>
      </MemoryRouter>,
    )

    expect(screen.getByText(/页面加载失败/)).toBeInTheDocument()
    expect(screen.getByText(/boom: chunk load failed/)).toBeInTheDocument()
    // 提示里明说重试会整页刷新（对 chunk 失败才可能恢复）
    expect(screen.getByText(/重试会整页刷新/)).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /重\s*试/ }))
    expect(reloadSpy).toHaveBeenCalledTimes(1)
  })
})
