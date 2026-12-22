// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * `DataManagement` 的上传前预检（t128 ⑤）
 *
 * 缺陷形状：超过 `web.max_upload_bytes` 的文件此前也要先把整包发出去，
 * 再由字节闸回 413。这里钉的是一条实测出来的产品后果：`GET /api/config`
 * 回显上限之后，页面用 `file.size` 就地拦下，服务层一次都不该被调用；
 * 没超限的文件照旧放行。
 *
 * 与 `DataManagement.upload.test.tsx` 分开：那份的共享装置不替身 `getConfig`，
 * 在这里加一条会改变它整批用例的前提。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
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

const MAX_UPLOAD_BYTES = 1024 * 1024

const spies = vi.hoisted(() => ({
  getDataFiles: null as unknown as ReturnType<typeof vi.fn>,
  getConfig: null as unknown as ReturnType<typeof vi.fn>,
  uploadData: null as unknown as ReturnType<typeof vi.fn>,
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  // vi.mock 工厂被提升到文件顶部：不能引用模块级常量（TDZ），这里在工厂内重建。
  const maxUploadBytes = 1024 * 1024
  spies.getDataFiles = vi.fn().mockResolvedValue({ files: [] })
  spies.getConfig = vi.fn().mockResolvedValue({
    multilingual: { enabled: true },
    web: { max_upload_bytes: maxUploadBytes },
  })
  spies.uploadData = vi.fn().mockResolvedValue({ success: true, path: 'x.json', count: 1 })
  return {
    ...actual,
    getDataFiles: spies.getDataFiles,
    getConfig: spies.getConfig,
    uploadData: spies.uploadData,
  }
})

import DataManagement from './DataManagement'

afterEach(() => {
  cleanup()
  message.destroy()
})

describe('上传前预检（t128 ⑤）', () => {
  it('超过 web.max_upload_bytes 的文件就地拦下，服务层零调用', async () => {
    const { container } = render(<DataManagement />)

    // 等上限真的取到（否则预检按设计跳过，本用例会假绿）
    await waitFor(() => expect(spies.getConfig).toHaveBeenCalled())
    const oversized = new File([new Uint8Array(2 * MAX_UPLOAD_BYTES)], 'big.json')
    await pickFile(container, oversized)

    await waitFor(() => expect(document.body.textContent).toContain('超过服务端上限'), {
      timeout: 10000,
    })
    expect(document.body.textContent).toContain('已在上传前拦下')
    expect(spies.uploadData).not.toHaveBeenCalled()
  })

  it('没超限的文件照旧交给服务层', async () => {
    const { container } = render(<DataManagement />)

    await waitFor(() => expect(spies.getConfig).toHaveBeenCalled())
    fireEvent.change(screen.getByLabelText('上传源格式'), { target: { value: 'json' } })
    const small = new File(['{"a": 1}'], 'small.json')
    await pickFile(container, small)

    await waitFor(() => expect(spies.uploadData).toHaveBeenCalledWith(small, 'json'))
  })
})

/** 同 `DataManagement.upload.test.tsx`：把文件塞进隐藏 input 并派发 change */
async function pickFile(container: HTMLElement, file: File): Promise<void> {
  const input = container.querySelector('input[type="file"]') as HTMLInputElement
  expect(input).toBeTruthy()
  Object.defineProperty(input, 'files', { value: [file], configurable: true })
  fireEvent.change(input)
  await new Promise((resolve) => setTimeout(resolve, 0))
}
