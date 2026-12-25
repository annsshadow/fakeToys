// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DataManagement 主分页表切文件失败的旧行残留（t466 / t453 候选2）
 *
 * 存在理由：a.json 已载入后切换到 b.jsonl，若 loadData reject，旧实现只弹 3 秒
 * toast，下拉已是 b.jsonl 而表格继续显示 a.json 的行与条数，用户会误以为在读新文件。
 *
 * 证伪方式：a.json 成功后切到 b.jsonl 且 loadData reject，断言旧行与旧条数都消失、
 * 出现持久「加载数据失败」错误面及后端 detail；点错误面「重试」恢复后显示 b.jsonl 行。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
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

const fx = vi.hoisted(() => {
  const A = { instruction: '甲问题', output: '甲回答' }
  const B = { instruction: '乙问题', output: '乙回答' }
  return {
    A,
    B,
    spies: {
      getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
      loadData: null as unknown as ReturnType<typeof vi.fn>,
    },
  }
})

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  fx.spies.loadData = vi.fn()
  return { ...actual, getDataFiles: fx.spies.getDataFiles, loadData: fx.spies.loadData }
})

import DataManagement from './DataManagement'

const { A, B, spies } = fx

beforeEach(() => {
  spies.loadData.mockReset()
})

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('DataManagement 主表切文件失败（t466）', () => {
  it('切文件取数失败时清旧行与旧条数，显示持久错误面，重试成功恢复', async () => {
    spies.loadData.mockImplementation((file: string) => {
      if (file === 'a.json') {
        return Promise.resolve({ items: [A], indices: [0], total: 1 })
      }
      return Promise.reject({ response: { status: 500, data: { detail: 'b.jsonl 读取失败' } } })
    })
    const { container } = render(<DataManagement />)
    const select = container.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(screen.getByText('甲问题')).toBeTruthy(), { timeout: 10000 })
    expect(screen.getByText('共 1 条')).toBeTruthy()

    fireEvent.change(select, { target: { value: 'b.jsonl' } })
    await waitFor(() => expect(screen.getByText('加载数据失败')).toBeTruthy(), { timeout: 10000 })
    expect(screen.getByText('b.jsonl 读取失败')).toBeTruthy()
    expect(screen.queryByText('甲问题')).toBeNull()
    expect(screen.queryByText('共 1 条')).toBeNull()

    const alert = screen.getByText('加载数据失败').closest('.ant-alert') as HTMLElement
    const retry = within(alert).getByRole('button', { name: /重\s*试/ })
    spies.loadData.mockImplementation((file: string) =>
      Promise.resolve({ items: [file === 'b.jsonl' ? B : A], indices: [0], total: 1 }),
    )
    fireEvent.click(retry)
    await waitFor(() => expect(screen.getByText('乙问题')).toBeTruthy(), { timeout: 10000 })
    expect(screen.getByText('共 1 条')).toBeTruthy()
    expect(screen.queryByText('加载数据失败')).toBeNull()
  })
})
