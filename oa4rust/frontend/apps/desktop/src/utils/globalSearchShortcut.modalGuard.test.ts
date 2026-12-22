// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t1030 · 全局搜索快捷键不得把焦点从打开的模态框里抢走。
 *
 * Ctrl/Cmd+K 是全局快捷键，但当焦点在 role=dialog aria-modal=true 的弹层内时，
 * 把焦点移到背景顶栏搜索框属于焦点逃逸（WCAG 2.4.3）：命令面板、确认框等打开时，
 * 背景快捷键必须让位给弹层。
 */
// @vitest-environment jsdom
import { afterEach, describe, expect, test } from 'vitest'
import { installGlobalSearchShortcut } from './globalSearchShortcut'

function press(target: Element, init: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key: 'k', bubbles: true, cancelable: true, ...init })
  target.dispatchEvent(event)
  return event
}

afterEach(() => {
  document.body.innerHTML = ''
})

describe('installGlobalSearchShortcut：模态框内不抢焦点（t1030）', () => {
  test('焦点在打开的模态框内：不拦截、不移动焦点', () => {
    const dispose = installGlobalSearchShortcut()
    document.body.innerHTML = `
      <input data-oa-global-search />
      <div role="dialog" aria-modal="true">
        <input id="inner" />
      </div>`
    const inner = document.getElementById('inner') as HTMLInputElement
    inner.focus()

    const event = press(inner, { ctrlKey: true })

    expect(event.defaultPrevented, '模态框内不得吞掉快捷键的默认行为').toBe(false)
    expect(document.activeElement, '焦点必须留在模态框内').toBe(inner)
    dispose()
  })

  test('模态框关闭后快捷键恢复（按事件发生时的 DOM 判断）', () => {
    const dispose = installGlobalSearchShortcut()
    document.body.innerHTML = `
      <input data-oa-global-search />
      <div role="dialog" aria-modal="true"><input id="inner" /></div>`
    const inner = document.getElementById('inner') as HTMLInputElement
    inner.focus()
    document.querySelector('[role="dialog"]')!.remove()

    const event = press(document.body, { ctrlKey: true })

    expect(event.defaultPrevented).toBe(true)
    expect(document.activeElement).toBe(document.querySelector('[data-oa-global-search]'))
    dispose()
  })
})
