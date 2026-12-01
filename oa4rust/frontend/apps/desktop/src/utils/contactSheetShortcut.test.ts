// @vitest-environment jsdom
// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

import { describe, expect, it, vi } from 'vitest'
import { installContactSheetShortcut } from './contactSheetShortcut'

function fire(init: KeyboardEventInit): KeyboardEvent {
  const e = new KeyboardEvent('keydown', { bubbles: true, cancelable: true, ...init })
  document.dispatchEvent(e)
  return e
}

describe('installContactSheetShortcut：多步表单键盘化', () => {
  it('Ctrl+Enter / Meta+Enter 触发下一步按钮并转移焦点', () => {
    document.body.innerHTML = '<button data-oa-contact-adv="next">下一步</button>'
    const btn = document.querySelector('button')!
    const click = vi.fn()
    btn.addEventListener('click', click)
    const dispose = installContactSheetShortcut(document)
    fire({ key: 'Enter', ctrlKey: true })
    expect(click).toHaveBeenCalledTimes(1)
    expect(document.activeElement).toBe(btn)
    fire({ key: 'Enter', metaKey: true })
    expect(click).toHaveBeenCalledTimes(2)
    dispose()
  })

  it('Alt+左 / Alt+右 切换上一步 / 下一步', () => {
    document.body.innerHTML =
      '<button data-oa-contact-adv="prev">上一步</button><button data-oa-contact-adv="next">下一步</button>'
    const [prev, next] = Array.from(document.querySelectorAll('button'))
    const prevClick = vi.fn()
    const nextClick = vi.fn()
    prev.addEventListener('click', prevClick)
    next.addEventListener('click', nextClick)
    const dispose = installContactSheetShortcut(document)
    fire({ key: 'ArrowLeft', altKey: true })
    expect(prevClick).toHaveBeenCalledTimes(1)
    fire({ key: 'ArrowRight', altKey: true })
    expect(nextClick).toHaveBeenCalledTimes(1)
    dispose()
  })

  it('普通 Enter / 普通箭头 / 带 shift 的组合一律不拦截', () => {
    document.body.innerHTML = '<button data-oa-contact-adv="next">下一步</button>'
    const btn = document.querySelector('button')!
    const click = vi.fn()
    btn.addEventListener('click', click)
    const dispose = installContactSheetShortcut(document)
    expect(fire({ key: 'Enter' }).defaultPrevented).toBe(false)
    expect(fire({ key: 'ArrowRight' }).defaultPrevented).toBe(false)
    expect(fire({ key: 'Enter', ctrlKey: true, shiftKey: true }).defaultPrevented).toBe(false)
    expect(click).not.toHaveBeenCalled()
    dispose()
  })

  it('没有目标按钮或按钮禁用时不 preventDefault', () => {
    document.body.innerHTML = '<button data-oa-contact-adv="next" disabled>下一步</button>'
    const dispose = installContactSheetShortcut(document)
    expect(fire({ key: 'Enter', ctrlKey: true }).defaultPrevented).toBe(false)
    document.body.innerHTML = ''
    expect(fire({ key: 'Enter', ctrlKey: true }).defaultPrevented).toBe(false)
    dispose()
  })

  it('scope 限定只响应指定容器内的按钮', () => {
    document.body.innerHTML =
      '<div data-oa-contact-scope="apply"><button data-oa-contact-adv="next">下一步</button></div>' +
      '<button data-oa-contact-adv="next">全局下一步</button>'
    const [scoped, global] = Array.from(document.querySelectorAll('button'))
    const scopedClick = vi.fn()
    const globalClick = vi.fn()
    scoped.addEventListener('click', scopedClick)
    global.addEventListener('click', globalClick)
    const dispose = installContactSheetShortcut(document, { scope: 'apply' })
    fire({ key: 'Enter', ctrlKey: true })
    expect(scopedClick).toHaveBeenCalledTimes(1)
    expect(globalClick).not.toHaveBeenCalled()
    dispose()
  })

  it('dispose 后不再响应', () => {
    document.body.innerHTML = '<button data-oa-contact-adv="next">下一步</button>'
    const btn = document.querySelector('button')!
    const click = vi.fn()
    btn.addEventListener('click', click)
    const dispose = installContactSheetShortcut(document)
    dispose()
    dispose()
    fire({ key: 'Enter', ctrlKey: true })
    expect(click).not.toHaveBeenCalled()
  })
})
