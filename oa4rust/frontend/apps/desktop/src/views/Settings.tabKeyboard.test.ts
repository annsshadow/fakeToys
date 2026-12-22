// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t994 · Settings 分组 tab 的键盘可达性。
 *
 * 修前 `<li role="tab" @click>` 既没有 tabindex 也没有 keydown：键盘用户无法聚焦、
 * 无法切换分组（只能鼠标）。本测试真挂载 Settings，断言 tab 可聚焦且
 * Enter / 空格切换分组（aria-selected 变化）。
 */
// @vitest-environment jsdom
import { createApp, nextTick } from 'vue'
import { beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@oa4rust/sdk', () => ({
  api: {
    get: () => Promise.resolve({ data: [] }),
    post: () => Promise.resolve({}),
  },
}))

vi.mock('../utils/toast', () => ({
  toast: { success: () => {}, error: () => {} },
}))

async function flush(): Promise<void> {
  for (let i = 0; i < 3; i++) {
    await nextTick()
    await new Promise((r) => setTimeout(r, 0))
  }
}

async function mount(): Promise<{ host: HTMLElement; unmount: () => void }> {
  const { default: Settings } = await import('./Settings.vue')
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(Settings)
  app.mount(host)
  await flush()
  return {
    host,
    unmount: () => {
      app.unmount()
      host.remove()
    },
  }
}

function tab(host: HTMLElement, label: string): HTMLElement {
  const el = Array.from(host.querySelectorAll('.s-item')).find((n) => n.textContent?.includes(label))
  if (!el) throw new Error('未找到分组: ' + label)
  return el as HTMLElement
}

function press(el: HTMLElement, key: string): void {
  el.dispatchEvent(new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true }))
}

beforeEach(() => {
  document.body.innerHTML = ''
})

describe('Settings 分组 tab 键盘可达（t994）', () => {
  it('tab 可聚焦，Enter 与空格都能切换分组', async () => {
    const { host, unmount } = await mount()

    const security = tab(host, '安全设置')
    expect(security.getAttribute('tabindex'), 'tab 必须可聚焦').toBe('0')
    security.focus()
    press(security, 'Enter')
    await flush()
    expect(security.getAttribute('aria-selected'), 'Enter 必须切换分组').toBe('true')

    const notify = tab(host, '通知配置')
    notify.focus()
    press(notify, ' ')
    await flush()
    expect(notify.getAttribute('aria-selected'), '空格必须切换分组').toBe('true')
    expect(security.getAttribute('aria-selected'), '旧分组必须取消选中').toBe('false')

    unmount()
  })
})
