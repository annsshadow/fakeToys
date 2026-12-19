// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 变换成功后的文件列表刷新与选择保留（t516）
 *
 * 旧实现有两处可证伪的问题：变换成功后**根本不刷新**文件列表（新产物要手动刷新页面才看得到），
 * 而刷新用的 `loadFiles` 又无条件把选择重置成 `files[0]`（上传成功复用同一条路径时也会跳走选择）。
 * 这里钉三件事：① 成功后确实重取列表；② 重取后按稳定键（文件名）保留选择；③ 文件真的没了才清空并提示。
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

const fx = vi.hoisted(() => ({
  CONVERT_OK: {
    input_file: 'a.json',
    output_file: 'out.jsonl',
    source_format: 'json',
    target_format: 'jsonl',
    input_count: 1,
    output_count: 1,
  },
  spies: {
    getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
    loadData: null as unknown as ReturnType<typeof vi.fn>,
    convertDataset: null as unknown as ReturnType<typeof vi.fn>,
  },
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.json' }] })
  fx.spies.loadData = vi.fn().mockResolvedValue({ items: [], indices: [], total: 0 })
  fx.spies.convertDataset = vi.fn().mockResolvedValue(fx.CONVERT_OK)
  return {
    ...actual,
    getDataFiles: fx.spies.getDataFiles,
    loadData: fx.spies.loadData,
    convertDataset: fx.spies.convertDataset,
  }
})

import DataManagement from './DataManagement'

const { CONVERT_OK, spies } = fx

beforeEach(() => {
  spies.getDataFiles.mockClear()
  spies.getDataFiles.mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.json' }] })
  spies.convertDataset.mockClear()
  spies.convertDataset.mockResolvedValue(CONVERT_OK)
})

afterEach(() => {
  cleanup()
  message.destroy()
})

/** 等文件列表落地：刚 render 那一瞬 `selectedFile` 还是空串，点按钮只会撞必填闸。 */
async function waitFiles(container: HTMLElement) {
  await waitFor(
    () => expect((container.querySelector('select') as HTMLSelectElement)?.value).toBe('a.json'),
    { timeout: 10000 },
  )
}

const fileSelect = (container: HTMLElement) =>
  container.querySelector('select') as HTMLSelectElement

async function runConvert() {
  fireEvent.change(screen.getByLabelText('转换输出文件名'), { target: { value: 'out.jsonl' } })
  fireEvent.click(screen.getByRole('button', { name: /转换选中的文件/ }))
  await waitFor(() => expect(spies.convertDataset).toHaveBeenCalledTimes(1))
}

describe('DataManagement 变换成功后刷新文件列表（t516）', () => {
  it('转换成功后重新拉一次文件列表', async () => {
    const { container } = render(<DataManagement />)
    await waitFiles(container)
    expect(spies.getDataFiles).toHaveBeenCalledTimes(1)

    await runConvert()

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
  })

  it('刷新后按文件名保留当前选择，不跳回第一份', async () => {
    const { container } = render(<DataManagement />)
    await waitFiles(container)
    fireEvent.change(fileSelect(container), { target: { value: 'b.json' } })
    expect(fileSelect(container).value).toBe('b.json')

    await runConvert()

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    expect(fileSelect(container).value).toBe('b.json')
  })

  it('选中的文件不在新列表里：清空选择并提示', async () => {
    const { container } = render(<DataManagement />)
    await waitFiles(container)
    fireEvent.change(fileSelect(container), { target: { value: 'b.json' } })
    spies.getDataFiles.mockResolvedValueOnce({ files: [{ name: 'a.json' }] })

    await runConvert()

    await waitFor(() => expect(spies.getDataFiles).toHaveBeenCalledTimes(2))
    // 原生 select 的 value 在选项里找不到时会回落到第一项（React 的受控行为），
    // 所以「已清空」用派生读数证明：依赖选择的家按钮被禁用。
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /转换选中的文件/ })).toBeDisabled(),
    )
    expect(document.body.textContent).toContain('已不在列表里')
  })
})
