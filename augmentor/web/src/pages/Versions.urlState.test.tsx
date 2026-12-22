// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 版本管理页 ?version= 的 URL 往返（t121）
 *
 * 存在理由：详情弹窗此前只在组件 state 里（t114 审计 ①）——刷新即丢、详情
 * 不可分享、后退不关弹窗。本用例钉住：① 深链直达详情；② 关闭弹窗后参数被
 * 消费掉（后退一次回到列表，而不是退回上一只弹窗）；③ 后退即关。
 *
 * 证伪：去掉 URL 同步后 ① 的弹窗断言与 ②③ 的地址断言全红。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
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
  spies: {
    getVersions: null as unknown as ReturnType<typeof vi.fn>,
    getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
    getVersion: null as unknown as ReturnType<typeof vi.fn>,
    getVersionHistory: null as unknown as ReturnType<typeof vi.fn>,
  },
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getVersions = vi.fn().mockResolvedValue({
    versions: [
      { version_id: 'v-1', label: '首版', description: 'd', created_at: 't', item_count: 12 },
      { version_id: 'v-2', label: '次版', description: 'e', created_at: 't2', item_count: 20 },
    ],
  })
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'seed.json' }] })
  fx.spies.getVersion = vi.fn().mockImplementation((id: string) =>
    Promise.resolve({
      version_id: id,
      label: id === 'v-1' ? '首版' : '次版',
      description: 'd',
      created_at: 't',
      item_count: 12,
      metadata: { source: 'seed.json' },
    }),
  )
  fx.spies.getVersionHistory = vi.fn().mockResolvedValue({ history: [] })
  return {
    ...actual,
    getVersions: fx.spies.getVersions,
    getDataFiles: fx.spies.getDataFiles,
    getVersion: fx.spies.getVersion,
    getVersionHistory: fx.spies.getVersionHistory,
  }
})

import Versions from './Versions'
import { UrlStateProvider } from '../components/UrlStateProvider'

const { spies } = fx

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
        <Versions />
        <Probe />
      </UrlStateProvider>
    </MemoryRouter>,
  )

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('Versions 详情的 ?version= URL 往返（t121）', () => {
  it('深链 ?version=v-1 直达详情弹窗', async () => {
    renderAt(['/versions?version=v-1'])

    await waitFor(() => expect(spies.getVersion).toHaveBeenCalledWith('v-1'))
    expect(await screen.findByText('版本详情：v-1')).toBeInTheDocument()
    expect(screen.getByTestId('version-metadata')).toHaveTextContent('seed.json')
  })

  it('点行内「详情」后地址栏带 version；关闭弹窗消费该历史条目', async () => {
    renderAt(['/versions'])
    await waitFor(() => expect(screen.getByText('首版')).toBeInTheDocument())

    fireEvent.click(screen.getAllByRole('button', { name: /详\s*情/ })[0])
    await waitFor(() => expect(screen.getByTestId('search').textContent).toBe('?version=v-1'))

    const title = await screen.findByText('版本详情：v-1')
    expect(title).toBeInTheDocument()
    fireEvent.click(screen.getByRole('button', { name: /关\s*闭/ }))
    // 同步断言：antd 关闭动画在 jsdom 里不结束（act 会一直等到用例超时），
    // 所以关弹窗之后不再用 waitFor；open=false 的证据是弹窗进入 leave 动画。
    expect(screen.getByTestId('search').textContent).toBe('')
    expect((document.querySelector('.ant-modal') as HTMLElement).className).toContain(
      'ant-zoom-leave',
    )
  })

  it('浏览器后退（参数消失）即关闭详情弹窗', async () => {
    renderAt(['/versions', '/versions?version=v-1'], 1)
    expect(await screen.findByText('版本详情：v-1')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: /go-back/ }))

    expect(screen.getByTestId('search').textContent).toBe('')
    expect((document.querySelector('.ant-modal') as HTMLElement).className).toContain(
      'ant-zoom-leave',
    )
  })
})
