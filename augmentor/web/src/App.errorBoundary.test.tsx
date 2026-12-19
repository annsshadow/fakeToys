// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 路由级错误边界（t621）
 *
 * 存在理由：App 的 11 个页面此前没有任何 ErrorBoundary，任一页面渲染期抛错
 * （例如后端回执 JSON 形状异常导致 .map 不是函数、字段访问 undefined 属性、
 * 第三方组件抛错）会冒泡到 React 根，整站白屏且侧栏导航一起消失 —— 用户
 * 连返回首页都做不到。Suspense 只兜 lazy 加载，不兜渲染错误。
 *
 * 证伪方式：把某页面替身做成渲染时抛错，渲染 App 后断言：① 出现兜底 UI
 * （而不是白屏）② 侧栏导航仍在 ③ 有「返回首页」可恢复入口 ④ 保留错误信息。
 * 旧实现（无边界）下 React 把整棵树卸载，断言全红。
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

vi.mock('echarts-for-react/lib/core', () => ({ default: () => <div data-testid="echarts-stub" /> }))

// 11 个页面替身；把「数据分析」(路由 /analysis) 做成渲染时抛错，其余正常。
vi.mock('./pages/DataManagement', () => ({ default: () => <div>page:data</div> }))
vi.mock('./pages/Dashboard', () => ({ default: () => <div>page:dashboard</div> }))
vi.mock('./pages/Augmentation', () => ({ default: () => <div>page:augment</div> }))
vi.mock('./pages/Quality', () => ({ default: () => <div>page:quality</div> }))
vi.mock('./pages/Security', () => ({ default: () => <div>page:security</div> }))
vi.mock('./pages/Export', () => ({ default: () => <div>page:export</div> }))
vi.mock('./pages/Analysis', () => ({
  default: () => {
    throw new Error('boom: bad json shape')
  },
}))
vi.mock('./pages/Multimodal', () => ({ default: () => <div>page:multimodal</div> }))
vi.mock('./pages/Versions', () => ({ default: () => <div>page:versions</div> }))
vi.mock('./pages/Settings', () => ({ default: () => <div>page:settings</div> }))
vi.mock('./pages/System', () => ({ default: () => <div>page:system</div> }))

import App from './App'

afterEach(() => {
  cleanup()
  vi.restoreAllMocks()
  window.history.replaceState(null, '', '/')
})

describe('路由级错误边界（t621）', () => {
  it('页面渲染抛错时显示兜底 UI 而非白屏，导航仍在且可返回首页', async () => {
    // React 会把渲染错误打到 console.error；测试里静音，避免噪声淹没断言
    vi.spyOn(console, 'error').mockImplementation(() => {})
    window.history.replaceState(null, '', '/analysis')

    render(<App />)

    // 兜底 UI 出现（关键词任选其一，用边界文案里确定存在的「页面加载失败」）
    await waitFor(() => expect(screen.getByText(/页面加载失败/)).toBeInTheDocument())
    // 侧栏导航仍在（没有整站白屏）
    expect(screen.getByRole('menuitem', { name: /系统状态/ })).toBeInTheDocument()
    // 保留错误信息
    expect(screen.getByText(/boom: bad json shape/)).toBeInTheDocument()
    // 可恢复入口：返回首页（路由 /）后渲染正常页面
    const back = screen.getByRole('button', { name: /返回首页/ })
    fireEvent.click(back)
    await waitFor(() => {
      expect(window.location.pathname).toBe('/')
      expect(screen.getByText('page:data')).toBeInTheDocument()
    })
  })
})
