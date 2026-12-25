// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 写动作忙态按动作键记账（t583）
 *
 * 存在理由：转换/合并/分割/采样/聚合/RAG/翻译/演示数据八张写卡曾共用单只 `loading`，
 * 任一只快失败或快成功都会在 finally 里把它清掉，仍在飞的慢动作（尤其是按 token 计费的
 * 翻译）按钮提前解除 loading，用户可再次点击发出第二笔计费请求。这一份钉两件事：
 * ① 翻译在飞时采样快失败：采样错误照常提示，但翻译按钮仍保持 loading，再点不重发；
 * ② 翻译最终返回后，自己那一格正常复位，不留下永久 loading。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'

const DUMMY_MSG = (() => {}) as unknown as ReturnType<typeof message.error>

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
  const TR_OK = {
    total: 25,
    batches: 3,
    batch_size: 10,
    target_lang: 'en',
    supported_langs: ['zh', 'en'],
    items: [{ instruction: 'TRANSLATED' }] as Record<string, unknown>[],
    token_usage: {
      calls: 3,
      prompt_tokens: 120,
      completion_tokens: 30,
      total_tokens: 150,
      estimated: true,
      estimated_cost_usd: 0.003,
    },
    output_file: 'translated.json',
    failed: 0,
    failed_indices: [] as number[],
    errors: [] as { index: number; error: string }[],
    errors_truncated: false,
  }
  return {
    TR_OK,
    spies: {
      getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
      loadData: null as unknown as ReturnType<typeof vi.fn>,
      translateDataset: null as unknown as ReturnType<typeof vi.fn>,
      sampleDataset: null as unknown as ReturnType<typeof vi.fn>,
    },
  }
})

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  fx.spies.getDataFiles = vi
    .fn()
    .mockResolvedValue({ files: [{ name: 'a.json' }, { name: 'b.jsonl' }] })
  fx.spies.loadData = vi.fn().mockResolvedValue({ items: [], total: 0 })
  fx.spies.translateDataset = vi.fn().mockResolvedValue(fx.TR_OK)
  fx.spies.sampleDataset = vi.fn().mockResolvedValue({})
  return {
    ...actual,
    getDataFiles: fx.spies.getDataFiles,
    loadData: fx.spies.loadData,
    translateDataset: fx.spies.translateDataset,
    sampleDataset: fx.spies.sampleDataset,
  }
})

import DataManagement from './DataManagement'

const { TR_OK, spies } = fx

afterEach(() => {
  cleanup()
  message.destroy()
  spies.translateDataset.mockClear().mockResolvedValue(TR_OK)
  spies.sampleDataset.mockClear().mockResolvedValue({})
})

beforeEach(() => {
  spies.getDataFiles.mockClear()
})

/** 等文件列表落地再点按钮（`selectedFile` 是异步设成 `files[0]` 的） */
async function waitFiles(container: HTMLElement) {
  await waitFor(
    () => expect((container.querySelector('select') as HTMLSelectElement)?.value).toBe('a.json'),
    { timeout: 10000 },
  )
}

const translateBtn = () => screen.getByRole('button', { name: /翻译并落盘/ })
const sampleBtn = () => screen.getByRole('button', { name: /采样选中的文件/ })

describe('DataManagement 写动作忙态按动作键记账（t583）', () => {
  it('翻译在飞时采样快失败，翻译按钮仍保持 loading 且再点不重发', async () => {
    const err = vi.spyOn(message, 'error').mockImplementation(() => DUMMY_MSG)
    let resolveTranslate!: (value: unknown) => void
    spies.translateDataset.mockReturnValue(
      new Promise((resolve) => {
        resolveTranslate = resolve
      }),
    )
    spies.sampleDataset.mockRejectedValue({
      response: { status: 400, data: { detail: '采样参数无效' } },
    })

    const { container } = render(<DataManagement />)
    await waitFiles(container)

    fireEvent.change(screen.getByLabelText('翻译输出文件名'), {
      target: { value: 'translated.json' },
    })
    fireEvent.click(screen.getByRole('checkbox', { name: /按 token 计费/ }))
    fireEvent.change(screen.getByLabelText('采样输出文件名'), {
      target: { value: 'sampled.json' },
    })

    // 同一拍内先后点两只写按钮（用户连点/键盘快速切换）：修复前共用一只 `loading`，
    // 两笔都能发出去；采样快失败在 finally 里清掉共用 loading，翻译按钮随之解除锁定。
    act(() => {
      ;(translateBtn() as HTMLButtonElement).click()
      ;(sampleBtn() as HTMLButtonElement).click()
    })
    await waitFor(() => expect(spies.translateDataset).toHaveBeenCalledTimes(1))
    await waitFor(() => expect(spies.sampleDataset).toHaveBeenCalledTimes(1))
    await waitFor(() => expect(err).toHaveBeenCalledWith(expect.stringContaining('采样参数无效')))

    // 采样快失败只清自己的忙态；翻译仍在飞，按钮必须仍是 loading，再点不许发第二笔计费请求
    expect(translateBtn().className).toContain('ant-btn-loading')
    fireEvent.click(translateBtn())
    expect(spies.translateDataset).toHaveBeenCalledTimes(1)
    expect(sampleBtn().className).not.toContain('ant-btn-loading')

    // 翻译最终返回后，自己那格正常复位，不留下永久 loading
    await act(async () => {
      resolveTranslate(TR_OK)
    })
    await waitFor(() => expect(translateBtn().className).not.toContain('ant-btn-loading'))
    expect(spies.translateDataset).toHaveBeenCalledTimes(1)
    err.mockRestore()
  })
})
