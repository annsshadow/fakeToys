// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 数据管理页顶部工具栏的窄视口布局（t17 F1 / t27）：
 * 1264px 视口下「文件选择 + 搜索」与「上传 + 演示 + 四个导出」若同排 nowrap，
 * 右侧导出按钮会被裁切、整页出现横向滚动条。这里钉住两条约束：
 * ① 工具栏外层允许换行；② 两组操作按钮自身也允许换行，导出按钮不依赖横向滚动才可见。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, render, screen } from '@testing-library/react'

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

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  return {
    ...actual,
    getDataFiles: vi.fn().mockResolvedValue({ files: [{ name: 'demo_data.json' }] }),
    loadData: vi.fn().mockResolvedValue({ items: [], total: 0 }),
    getConfig: vi.fn().mockResolvedValue({ multilingual: { enabled: true } }),
  }
})

import DataManagement from './DataManagement'

afterEach(() => cleanup())

const TOOLBAR_WRAP_CLASS = 'pct-aug-mb4-dflex-fwwrap-aicenter-gap8'

const isWrap = (el: HTMLElement): boolean =>
  el.style.flexWrap === 'wrap' ||
  el.classList.contains('ant-space-wrap') ||
  el.classList.contains(TOOLBAR_WRAP_CLASS)

const isFlexWrap = (el: HTMLElement): boolean =>
  (el.style.display === 'flex' && el.style.flexWrap === 'wrap') ||
  el.classList.contains(TOOLBAR_WRAP_CLASS)

/** 从按钮往上先过 Space 组、再过工具栏外层；两层都必须允许换行 */
const hasTwoWrappingLayers = (el: HTMLElement): boolean => {
  let groupWraps = false
  for (let cur: HTMLElement | null = el.parentElement; cur; cur = cur.parentElement) {
    if (isWrap(cur)) groupWraps = true
    if (isFlexWrap(cur)) {
      return groupWraps
    }
  }
  return false
}

describe('数据管理页顶部工具栏响应式布局', () => {
  it('四个导出按钮都在允许换行的工具栏组内，窄视口下不被裁切', async () => {
    render(<DataManagement />)
    for (const label of ['导出 JSONL', '导出 Llama-Factory', '导出 Alpaca', '导出 ShareGPT']) {
      const btn = await screen.findByRole('button', { name: new RegExp(label) })
      expect(hasTwoWrappingLayers(btn)).toBe(true)
    }
  })
})
