// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 列表请求的竞态（T110）
 *
 * 存在理由：`loadDataList` 没有请求序号，切换文件 / 翻页 / 搜索时先发的那次请求如果后到，
 * 会把新结果整批覆盖回旧文件的数据（表格显示的条目和顶部的文件下拉对不上，行下标也跟着
 * 错一页）。共享组件 `DataList` 在 t39 已经用 `previewSeq` 修过同一类问题，本页自己那份
 * 列表请求却漏了——这一份用例把「先发后到不得覆盖」钉在页面层。
 *
 * 证伪方式：第一次请求（a.json）挂起，切到 b.jsonl 让第二次请求立即返回；随后才放行
 * 第一次。旧实现会把「甲问题」写回表格（红），有序号守卫时忽略旧响应（绿）。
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

function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((r) => {
    resolve = r
  })
  return { promise, resolve }
}

beforeEach(() => {
  spies.loadData.mockReset()
})

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('DataManagement 的列表请求序号', () => {
  it('切换文件后，先发后到的旧响应不得覆盖新文件的列表', async () => {
    const slowA = deferred<{ items: (typeof A)[]; indices: number[]; total: number }>()
    spies.loadData.mockImplementation((file: string) =>
      file === 'a.json' ? slowA.promise : Promise.resolve({ items: [B], indices: [0], total: 1 }),
    )
    const { container } = render(<DataManagement />)
    const select = container.querySelector('select') as HTMLSelectElement
    await waitFor(() => expect(select.value).toBe('a.json'), { timeout: 10000 })

    fireEvent.change(select, { target: { value: 'b.jsonl' } })
    await waitFor(() => expect(screen.getByText('乙问题')).toBeTruthy(), { timeout: 10000 })

    // 旧请求此刻才回来：它对应的是 a.json，不能把 b.jsonl 的列表盖回去
    slowA.resolve({ items: [A], indices: [0], total: 1 })
    await new Promise((r) => setTimeout(r, 50))

    expect(screen.queryByText('甲问题')).toBeNull()
    expect(screen.getByText('乙问题')).toBeTruthy()
  })
})
