// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t651：大列表渲染窗口的大规模验证（在 t627 的 200 行窗口之上补强）。
 *
 * 存在理由：T627.largeListWindow.test.tsx 用 800 行证明「窗口存在」，但没覆盖
 * 任务要求的两件事——① 真正的大规模数据源（10 万行会让 vitest worker OOM，
 * 这里用可复现的 2 万行）下 DOM 是否仍有界；② 首屏是否可用（第一行可见、
 * 分页器仍显示真实 total）。
 *
 * 判据：mock 2 万行时，一次性渲染的 DOM 行数必须 ≤ 200（窗口上限），而不是
 * 等于数据源条数；同时首屏第一行可见、total 如实回显。
 *
 * 证伪方式：临时把 `DataManagement.tsx` 的
 * `dataSource={data.slice(0, LIST_RENDER_WINDOW)}` 改回 `dataSource={data}` →
 * 本用例精确变红；字节级还原后 SHA256 一致。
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
  const ROW_COUNT = 20000
  const items = Array.from({ length: ROW_COUNT }, (_, i) => ({
    instruction: `规模问题 ${i}`,
    output: `规模回答 ${i}`,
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
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'scale.json' }] })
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

describe('t651 大列表渲染窗口的大规模验证', () => {
  it('2 万行数据源下 DOM 行数受窗口上限约束，且首屏可用', async () => {
    const { container } = render(<DataManagement />)
    await waitFor(
      () =>
        expect(
          container.querySelectorAll('.ant-table-tbody tr.ant-table-row').length,
        ).toBeGreaterThan(0),
      { timeout: 15000 },
    )

    const renderedRows = container.querySelectorAll('.ant-table-tbody tr.ant-table-row').length
    // ① DOM 行数有界：等于窗口上限 200，而不是数据源的 2 万行。
    expect(renderedRows).toBe(WINDOW_CAP)
    expect(renderedRows).toBeLessThan(ROW_COUNT)

    // ② 首屏可用：第一行真实可见，分页器如实回显总量（不是被窗口截断后的 200）。
    expect(container.textContent).toContain('规模问题 0')
    expect(container.textContent).toContain(`共 ${ROW_COUNT} 条`)
  })
})
