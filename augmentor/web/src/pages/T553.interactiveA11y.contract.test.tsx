// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * T553 交互级 a11y 可执行验证（把 t547 记为「静态不可判定」的项变成可证伪契约）
 *
 * 只钉**项目代码的行为**，以真实 DOM 断言，不重写 antd：
 *   ① 导出失败的服务端判决文案必须出现在 [role="alert"] 节点里（读屏能感知）。
 *      若有人把 message.error 换成 console.error / 静默吞掉，此用例必红。
 *   ② 导出弹窗打开时是 role="dialog" + aria-modal="true" + 有关闭按钮可读名。
 *      若某天把 Modal 换成裸 div 或关掉语义，必红。
 *   ③ Esc 关闭弹窗触发 onClose。若关闭连线坏掉，必红。
 *
 * antd 6 原生已给 message.error / Alert 加 role="alert"、给 Modal 加 dialog 语义
 * 与 Esc 关闭；本组把它们钉成回归守卫，防止升级/重构时静默退化。
 *
 * 焦点进入 dialog / 焦点陷阱 / 焦点环 / 对比度：jsdom 无真实 focus 管理与
 * 像素比对，实测无法判定（探针：打开后 activeElement 仍停在 body），如实记为
 * 未验证，不写假断言、不盲改样式。
 */
import { afterEach, describe, expect, it, vi } from 'vitest'
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { message } from 'antd'

// antd 6 的 Modal/Form/Select/Table 挂载期依赖 matchMedia 与 ResizeObserver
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
  batchExport: vi.fn(),
  previewExport: vi.fn(),
}))

vi.mock('../services/api', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../services/api')>()
  return { ...actual, batchExport: spies.batchExport, previewExport: spies.previewExport }
})

import ExportDialog from '../components/ExportDialog'

afterEach(() => {
  cleanup()
  message.destroy()
  vi.clearAllMocks()
})

describe('T553 交互级 a11y 可执行验证', () => {
  it('导出失败的服务端判决文案以 role=alert 被读屏感知', async () => {
    const detail = '输出目录不在白名单内'
    spies.batchExport.mockRejectedValue({ response: { data: { detail } } })
    render(<ExportDialog inputFile="a.json" open onClose={() => {}} />)

    fireEvent.change(screen.getByPlaceholderText('例如 exports'), {
      target: { value: 'exports' },
    })
    // antd 在两个汉字之间插空格 ⇒ 可访问名是「导 出」
    fireEvent.click(screen.getByRole('button', { name: /导\s*出/ }))

    await waitFor(() => {
      const alerts = Array.from(document.querySelectorAll('[role="alert"]'))
      expect(alerts.some((el) => el.textContent?.includes(detail))).toBe(true)
    })
  })

  it('导出弹窗打开时有 dialog 语义与可访问的关闭按钮', () => {
    render(<ExportDialog inputFile="a.json" open onClose={() => {}} />)

    const dialog = document.querySelector('[role="dialog"]')
    expect(dialog).not.toBeNull()
    expect(dialog?.getAttribute('aria-modal')).toBe('true')
    expect(dialog?.getAttribute('aria-labelledby')).toBeTruthy()
    expect(screen.getByRole('button', { name: /close/i })).toBeTruthy()
  })

  it('Esc 关闭导出弹窗触发 onClose', async () => {
    const onClose = vi.fn()
    render(<ExportDialog inputFile="a.json" open onClose={onClose} />)
    await waitFor(() => expect(document.querySelector('[role="dialog"]')).not.toBeNull())

    fireEvent.keyDown(document, { key: 'Escape', code: 'Escape', keyCode: 27 })

    await waitFor(() => expect(onClose).toHaveBeenCalledTimes(1))
  })
})
