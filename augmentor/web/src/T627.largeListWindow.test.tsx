// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t627：大列表渲染窗口上限（纵深防御）
 *
 * 存在理由：`DataManagement` 主表完全信任后端返回的 `items` 条数，直接整批塞进
 * `dataSource`。正常路径靠服务端分页（pageSize=20，UI 上限 100，后端 clamp 1000）
 * 把行数压在百级；但一旦后端异常返回超大列表（clamp 失效 / 内部调用 / 未来 bug），
 * 一次渲染全部行会 OOM——实测 10 万行直接打爆 4GB 堆（vitest worker exit 134）。
 *
 * 判据：渲染行数必须受窗口上限约束，而不是等于数据源条数。
 *
 * 证伪方式：mock `loadData` 返回 800 行（>上限 200，但不足以拖垮测试），断言
 * 主表渲染行数 ≤ 200。旧实现渲染全部 800 行（红）；有窗口上限时只渲染 200 行（绿）。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render, waitFor } from '@testing-library/react'
import { message } from 'antd'

window.matchMedia =
  window.matchMedia ||
  ((q: string) =>
    ({
      matches: false,
      media: q,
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
  const ROW_COUNT = 800
  const items = Array.from({ length: ROW_COUNT }, (_, i) => ({
    instruction: `问题 ${i}`,
    output: `回答 ${i}`,
  }))
  return {
    ROW_COUNT,
    WINDOW_CAP: 200,
    spies: {
      getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
      loadData: null as unknown as ReturnType<typeof vi.fn>,
    },
    items,
  }
})

const { ROW_COUNT, WINDOW_CAP } = fx

vi.mock('./services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./services/api')>()
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'big.json' }] })
  fx.spies.loadData = vi.fn().mockResolvedValue({
    items: fx.items,
    indices: fx.items.map((_, i) => i),
    total: fx.ROW_COUNT,
  })
  return { ...actual, getDataFiles: fx.spies.getDataFiles, loadData: fx.spies.loadData }
})

import DataManagement from './pages/DataManagement'

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('t627 大列表渲染窗口上限', () => {
  it('后端返回 800 行时，主表渲染行数受窗口上限约束而非等于数据量', async () => {
    const { container } = render(<DataManagement />)
    await waitFor(
      () =>
        expect(
          container.querySelectorAll('.ant-table-tbody tr.ant-table-row').length,
        ).toBeGreaterThan(0),
      { timeout: 10000 },
    )
    const renderedRows = container.querySelectorAll('.ant-table-tbody tr.ant-table-row').length
    expect(renderedRows).toBeLessThanOrEqual(WINDOW_CAP)
    expect(renderedRows).toBeLessThan(ROW_COUNT)
  })
})
