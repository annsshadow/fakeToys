// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 数据管理页 dataset/page 的 URL 往返（t121）
 *
 * 存在理由：此前全站零 URL 参数解析（t114 审计 ①）——选中文件、页码只活在
 * 组件 state 里，刷新即丢、详情不可分享、后退不回到上一份数据集。
 * 本用例钉住：① 深链 ?dataset=&page= 直达同一视图；② 用户切换后地址栏跟随；
 * ③ 后退把上一份数据集带回来；④ 垃圾页码按 1 处理。
 *
 * 证伪方式：去掉 DataManagement 里的 URL 同步后，②③ 的地址断言与 ① 的初始
 * 选中断言全红（页面只认内存 state）。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { MemoryRouter, useLocation, useNavigate } from 'react-router-dom'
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
  // vi.mock 工厂会被提升到文件顶部：默认实现必须也住在 hoisted 里，不能引用普通顶层函数。
  defaultLoadData: () =>
    Promise.resolve({
      items: [{ instruction: '问', output: '答' }],
      indices: [0],
      total: 40,
    }),
  spies: {
    getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
    loadData: null as unknown as ReturnType<typeof vi.fn>,
    getConfig: null as unknown as ReturnType<typeof vi.fn>,
  },
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({
    files: [{ name: 'a.json' }, { name: 'b.json' }],
  })
  fx.spies.loadData = vi.fn().mockImplementation(fx.defaultLoadData)
  fx.spies.getConfig = vi.fn().mockResolvedValue({ multilingual: { enabled: true } })
  return {
    ...actual,
    getDataFiles: fx.spies.getDataFiles,
    loadData: fx.spies.loadData,
    getConfig: fx.spies.getConfig,
  }
})

import DataManagement from './DataManagement'
import { UrlStateProvider } from '../components/UrlStateProvider'

const { spies } = fx

/** 把当前查询串与后退入口暴露给用例（MemoryRouter 下没有 window.location 可看）。 */
function Probe() {
  const location = useLocation()
  const navigate = useNavigate()
  return (
    <>
      <div data-testid="search">{location.search}</div>
      <button onClick={() => navigate(-1)}>go-back</button>
    </>
  )
}

const renderAt = (entries: string[], initialIndex?: number) =>
  render(
    <MemoryRouter initialEntries={entries} initialIndex={initialIndex}>
      <UrlStateProvider>
        <DataManagement />
        <Probe />
      </UrlStateProvider>
    </MemoryRouter>,
  )

beforeEach(() => {
  spies.loadData.mockClear()
  spies.loadData.mockImplementation(fx.defaultLoadData)
})

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('DataManagement 的 dataset/page URL 往返（t121）', () => {
  it('深链 ?dataset=b.json&page=2 直达同一视图：选中 b.json 且按第 2 页取数', async () => {
    const { container } = renderAt(['/?dataset=b.json&page=2'])
    const select = container.querySelector('select') as HTMLSelectElement

    await waitFor(() => expect(select.value).toBe('b.json'), { timeout: 10000 })
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('b.json', 2, 20, ''))
  })

  it('用户切换数据集后地址栏跟随（dataset 写入、页码复位）', async () => {
    const { container } = renderAt(['/?dataset=a.json&page=2'])
    const select = container.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(select.value).toBe('a.json'), { timeout: 10000 })

    fireEvent.change(select, { target: { value: 'b.json' } })

    await waitFor(() => expect(screen.getByTestId('search').textContent).toBe('?dataset=b.json'))
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('b.json', 1, 20, ''))
  })

  it('翻页后 page 写入地址栏，后退把上一份数据集带回来', async () => {
    const { container } = renderAt(['/?dataset=a.json', '/?dataset=b.json&page=2'], 1)
    const select = container.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(select.value).toBe('b.json'), { timeout: 10000 })
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('b.json', 2, 20, ''))

    fireEvent.click(screen.getByRole('button', { name: /go-back/ }))

    await waitFor(() => expect(select.value).toBe('a.json'))
    expect(screen.getByTestId('search').textContent).toBe('?dataset=a.json')
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('a.json', 1, 20, ''))
  })

  it('垃圾页码参数按第 1 页处理', async () => {
    renderAt(['/?page=abc'])
    await waitFor(() => expect(spies.loadData).toHaveBeenCalledWith('a.json', 1, 20, ''), {
      timeout: 10000,
    })
  })

  it('深链页码越界（文件只有 5 条）时回退第 1 页并重取，且地址栏去掉 page', async () => {
    // 浏览器实测的回归：首个响应 total=5 推出的 maxPage 与初始值同为 1，
    // 依赖不变化的 ref 不会触发 clamp effect，页面永远停在空的第 2 页。
    spies.loadData.mockImplementation((_file: string, page: number) =>
      Promise.resolve({
        items: page === 2 ? [] : [{ instruction: '问', output: '答' }],
        indices: page === 2 ? [] : [0],
        total: 5,
      }),
    )
    renderAt(['/?dataset=b.json&page=2'])

    await waitFor(() => expect(spies.loadData).toHaveBeenLastCalledWith('b.json', 1, 20, ''))
    await waitFor(() => expect(screen.getByTestId('search').textContent).toBe('?dataset=b.json'))
  })
})
