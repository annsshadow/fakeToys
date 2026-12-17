// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 数据管理页的文件类动作闸（t92，产品口径：未选中文件时禁用 + tooltip「先选择文件」）
 *
 * 存在理由：动作条常驻渲染，而转换/合并/分割/采样/聚合/RAG/翻译/导出都只对「选中的那一份」
 * 有意义。旧实现在没有选中文件时按钮照样可点，点下去才在 handler 里报「需要选中源文件」。
 * 这里钉的是渲染面：文件列表为空时每个按钮 disabled 且 hover 出提示；选中后恢复可点；
 * 把选择清回空串又变回 disabled。旧实现第一、三处实测红灯。
 */
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { fireEvent, render, screen, waitFor } from '@testing-library/react'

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
  fx.spies.loadData = vi.fn().mockResolvedValue({ items: [], total: 0 })
  return { ...actual, getDataFiles: fx.spies.getDataFiles, loadData: fx.spies.loadData }
})

import DataManagement from './DataManagement'

const { spies } = fx

/** 依赖「选中文件」的动作按钮文案（翻译另有计费勾选闸，不在此列）。 */
const FILE_ACTIONS = [
  '转换选中的文件',
  '合并勾选的文件',
  '分割选中的文件',
  '采样选中的文件',
  '聚合勾选的来源',
  '转成 RAG 格式',
  '导出 JSONL',
]

const button = (name: string) => screen.getByRole('button', { name: new RegExp(name) })

describe('未选中文件时的动作闸', () => {
  beforeEach(() => {
    spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }] })
    spies.loadData.mockClear()
  })

  it('文件列表为空：文件类动作全部禁用，并在 hover 时说明「先选择文件」', async () => {
    spies.getDataFiles.mockResolvedValueOnce({ files: [] })
    render(<DataManagement />)

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalled())
    for (const name of FILE_ACTIONS) {
      await waitFor(() => expect(button(name)).toBeDisabled())
    }
    expect(spies.loadData).not.toHaveBeenCalled()

    fireEvent.mouseEnter(button('转换选中的文件').parentElement as HTMLElement)
    expect(await screen.findByText('先选择文件')).toBeInTheDocument()

    // 计费确认不是「可点」的充分条件：没有文件时勾上了翻译仍然禁用。
    fireEvent.click(screen.getByRole('checkbox', { name: /按 token 计费/ }))
    expect(button('翻译并落盘')).toBeDisabled()
  })

  it('选中文件后可点；把选择清回空串又重新禁用', async () => {
    const { container } = render(<DataManagement />)
    const select = container.querySelector('select') as HTMLSelectElement

    await waitFor(() => expect(select.value).toBe('a.json'))
    expect(button('转换选中的文件')).toBeEnabled()
    expect(button('导出 JSONL')).toBeEnabled()

    fireEvent.change(select, { target: { value: '' } })
    await waitFor(() => expect(button('转换选中的文件')).toBeDisabled())
    expect(button('导出 JSONL')).toBeDisabled()
  })

  it('聚合：已选文件但未勾来源时禁用并提示，勾上来源后可点', async () => {
    const { container } = render(<DataManagement />)
    await waitFor(() =>
      expect((container.querySelector('select') as HTMLSelectElement).value).toBe('a.json'),
    )

    // 未勾来源 ⇒ 禁用（旧实现可点，点了只收一句 warning）
    expect(button('聚合勾选的来源')).toBeDisabled()
    fireEvent.mouseEnter(button('聚合勾选的来源').parentElement as HTMLElement)
    expect(await screen.findByText('先勾选至少一个来源')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('checkbox', { name: '聚合来源 a.json' }))
    await waitFor(() => expect(button('聚合勾选的来源')).toBeEnabled())

    // 取消勾选又回到禁用
    fireEvent.click(screen.getByRole('checkbox', { name: '聚合来源 a.json' }))
    await waitFor(() => expect(button('聚合勾选的来源')).toBeDisabled())
  })
})
