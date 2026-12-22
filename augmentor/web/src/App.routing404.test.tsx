// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 未知地址的 404 兜底（t121）
 *
 * 存在理由：没有 catch-all 时，/does-not-exist、/index.html、/versions/v_1 这类
 * 地址在内容区渲染成**空白**，侧栏还高亮着别的菜单项，用户分不清是加载中、
 * 白屏还是地址错了（t114 审计：中 1，App.tsx:149-161 无守卫）。
 *
 * 证伪方式：去掉 <Route path="*"> 后这些地址内容区为空，断言「页面不存在」全红。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'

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

// 11 个页面替身：这个用例只关心路由表，不挂整页。
vi.mock('./pages/DataManagement', () => ({ default: () => <div>page:data</div> }))
vi.mock('./pages/Dashboard', () => ({ default: () => <div>page:dashboard</div> }))
vi.mock('./pages/Augmentation', () => ({ default: () => <div>page:augment</div> }))
vi.mock('./pages/Quality', () => ({ default: () => <div>page:quality</div> }))
vi.mock('./pages/Security', () => ({ default: () => <div>page:security</div> }))
vi.mock('./pages/Export', () => ({ default: () => <div>page:export</div> }))
vi.mock('./pages/Analysis', () => ({ default: () => <div>page:analysis</div> }))
vi.mock('./pages/Multimodal', () => ({ default: () => <div>page:multimodal</div> }))
vi.mock('./pages/Versions', () => ({ default: () => <div>page:versions</div> }))
vi.mock('./pages/Settings', () => ({ default: () => <div>page:settings</div> }))
vi.mock('./pages/System', () => ({ default: () => <div>page:system</div> }))

import App from './App'

afterEach(() => {
  cleanup()
  window.history.replaceState(null, '', '/')
})

describe('未知地址显示可读 404（t121）', () => {
  it.each([
    ['拼错的路径', '/does-not-exist'],
    ['静态入口名', '/index.html'],
    ['旧的伪详情深链', '/versions/v_1'],
  ])('%s（%s）不再空白，渲染 404 页且导航仍在', async (_why, path) => {
    window.history.replaceState(null, '', path)
    render(<App />)

    await waitFor(() => expect(screen.getByText('页面不存在')).toBeInTheDocument())
    // 把用户访问的原地址显示出来，便于发现拼写问题
    expect(screen.getByTestId('not-found-path')).toHaveTextContent(path)
    // 侧栏导航仍在（不是整站白屏）
    expect(screen.getByRole('menuitem', { name: /数据管理/ })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: /返回首页/ })).toBeInTheDocument()
  })

  it('404 页「返回首页」回到数据管理页', async () => {
    window.history.replaceState(null, '', '/does-not-exist')
    render(<App />)
    await waitFor(() => expect(screen.getByText('页面不存在')).toBeInTheDocument())

    fireEvent.click(screen.getByRole('button', { name: /返回首页/ }))
    await waitFor(() => {
      expect(window.location.pathname).toBe('/')
      expect(screen.getByText('page:data')).toBeInTheDocument()
    })
  })
})
