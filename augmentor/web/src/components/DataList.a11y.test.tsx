// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * DataList 的可访问名字（T113）
 *
 * 存在理由：数据集下拉与预览搜索框此前只有 `placeholder`。antd 的占位符渲染成
 * 一个普通 span，不是控件的名字 ⇒ 读屏用户听到的只有「组合框」「文本框」，不知道
 * 这个控件是干什么的。这一份按可及名取控件：旧实现两处都红，补上 `aria-label` 后转绿。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render, screen } from '@testing-library/react'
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

const spies = vi.hoisted(() => ({
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  loadData: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [{ name: 'a.json' }] })
  spies.loadData = vi.fn().mockResolvedValue({ items: [], total: 0 })
  return { ...actual, getDataFiles: spies.getDataFiles, loadData: spies.loadData }
})

import DataList from './DataList'

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('DataList 的可访问名字', () => {
  it('数据集下拉与预览搜索框都有说得清的可及名', async () => {
    render(<DataList value="a.json" onChange={() => {}} />)
    expect(await screen.findByRole('combobox', { name: '选择数据集' })).toBeTruthy()
    expect(screen.getByRole('searchbox', { name: '搜索问题或回答' })).toBeTruthy()
  })
})
