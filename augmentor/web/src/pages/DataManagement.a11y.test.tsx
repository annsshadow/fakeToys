// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 的可访问名字（T107）
 *
 * 存在理由：文件下拉是裸原生 `<select>`（没有 label/aria-label），行内「编辑 / 删除」是
 * 仅图标按钮（可及名来自图标的 `aria-label`，即英文的 edit / delete）。读屏用户听到的
 * 名字因此是「组合框」「edit」「delete」，与界面上的中文对不上，也没说清是对哪一行操作。
 *
 * 这一份按**可及名**取控件：旧实现三处全红（下拉无名、两个按钮是图标英文名），
 * 补上中文 `aria-label` 后转绿。断言的是名字本身，不是 aria 属性的有无。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render, screen, waitFor } from '@testing-library/react'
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
    getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
    loadData: null as unknown as ReturnType<typeof vi.fn>,
  },
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'a.json' }] })
  fx.spies.loadData = vi.fn().mockResolvedValue({
    items: [{ instruction: '问一句', output: '答一句' }],
    indices: [0],
    total: 1,
  })
  return { ...actual, getDataFiles: fx.spies.getDataFiles, loadData: fx.spies.loadData }
})

import DataManagement from './DataManagement'

const { spies } = fx

afterEach(() => {
  cleanup()
  message.destroy()
})

beforeEach(() => {
  spies.getDataFiles.mockClear()
  spies.loadData.mockClear()
})

describe('DataManagement 的可访问名字', () => {
  it('文件下拉与每行的编辑/删除按钮都有说得清的中文可及名', async () => {
    const { container } = render(<DataManagement />)
    // 文件列表是异步落地的：先等下拉有值，再按可及名取控件
    await waitFor(
      () => expect((container.querySelector('select') as HTMLSelectElement)?.value).toBe('a.json'),
      { timeout: 10000 },
    )
    // ① 原生 select 此前无任何 label ⇒ 可及名为空
    expect(screen.getByRole('combobox', { name: '选择数据文件' })).toBeTruthy()
    // ② 仅图标按钮此前只剩图标自带的英文名 edit / delete
    await waitFor(() => expect(screen.getByRole('button', { name: '编辑这条数据' })).toBeTruthy())
    expect(screen.getByRole('button', { name: '删除这条数据' })).toBeTruthy()
  })
})
