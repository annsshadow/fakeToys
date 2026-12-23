// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t357：回滚不存在版本不得提示成功。
 *
 * 与 Versions.test.tsx 不同，这里不替身服务层：只 mock axios 实例，让真实的
 * `rollbackVersion` → `apiErrorDetail` → Versions 页整条链跑起来。后端契约是
 * HTTP 200 + `{success:false}`（tests/integration/test_api.py:549-553），
 * 修前页面会提示「回滚成功」并刷新列表；修后必须展示可读失败原因且不刷新。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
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

const mocks = vi.hoisted(() => {
  const instance = {
    get: vi.fn(),
    post: vi.fn(),
    put: vi.fn(),
    delete: vi.fn(),
    interceptors: {
      request: { use: vi.fn() },
      response: { use: vi.fn() },
    },
  }
  return { instance, create: vi.fn(() => instance) }
})

vi.mock('axios', () => ({
  default: { create: mocks.create },
}))

import Versions from './Versions'

const { instance } = mocks
const versions = [
  {
    version_id: 'v_ghost',
    label: '幽灵版本',
    description: '',
    created_at: 't',
    item_count: 0,
    current: false,
    parent_version: null,
  },
]

beforeEach(() => {
  instance.get.mockImplementation((url: string) => {
    if (url === '/versions') return Promise.resolve({ data: { versions } })
    if (url === '/data/list?all_files=true') return Promise.resolve({ data: { files: [] } })
    if (url.startsWith('/versions/history')) return Promise.resolve({ data: { history: [] } })
    return Promise.reject(new Error(`unexpected GET ${url}`))
  })
  instance.post.mockImplementation((url: string) => {
    if (url === '/versions/v_ghost/rollback') return Promise.resolve({ data: { success: false } })
    return Promise.reject(new Error(`unexpected POST ${url}`))
  })
})

afterEach(() => {
  cleanup()
  message.destroy()
  vi.restoreAllMocks()
})

describe('Versions 回滚业务失败（t357）', () => {
  it('后端返回 success:false：不提示回滚成功，展示可读原因，也不刷新列表', async () => {
    const ok = vi.spyOn(message, 'success')
    const err = vi.spyOn(message, 'error')
    render(<Versions />)

    await waitFor(() => expect(screen.getByText('幽灵版本')).toBeInTheDocument())
    const getsAfterLoad = instance.get.mock.calls.length
    const row = document.querySelector('tbody tr.ant-table-row') as HTMLElement
    const rollbackButton = Array.from(row.querySelectorAll('button')).find((button) =>
      button.textContent?.includes('回滚'),
    ) as HTMLButtonElement
    fireEvent.click(rollbackButton)
    fireEvent.click(await screen.findByRole('button', { name: /OK|确定/ }))

    await waitFor(() => expect(err).toHaveBeenCalledWith('回滚失败：版本不存在或已被删除'))
    expect(ok).not.toHaveBeenCalledWith('回滚成功')
    expect(instance.post).toHaveBeenCalledWith('/versions/v_ghost/rollback')
    expect(instance.get).toHaveBeenCalledTimes(getsAfterLoad)
  })
})
