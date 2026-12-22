// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t772 AppShell 移动端抽屉键盘可用性：真挂载 AppShell（jsdom），
 * 断言 aria-expanded 同步、焦点进入抽屉、Escape 关闭并归还焦点、Tab 不逃出抽屉、关闭态 inert。
 * AppShell 的既有 jsdom 测试在 packages/ui；本单按要求放在 apps/desktop，通过其 vite alias 指向 ui 源码。
 */
// @vitest-environment jsdom
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, defineComponent, h, nextTick, type App as VueApp } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'
import AppShell from '@oa4rust/ui/components/AppShell.vue'

const PageStub = defineComponent({
  name: 'PageStub',
  render: () => h('div', { class: 'page-stub' }, '内容区'),
})

// 与 packages/ui/src/components/focusTrap.ts 的 FOCUSABLE 保持一致
const FOCUSABLE = [
  'a[href]',
  'button:not([disabled])',
  'input:not([disabled])',
  'select:not([disabled])',
  'textarea:not([disabled])',
  '[tabindex]:not([tabindex="-1"])',
].join(',')

let mounted: { app: VueApp; host: HTMLElement } | null = null

function setViewport(width: number): void {
  Object.defineProperty(window, 'innerWidth', { value: width, configurable: true })
  window.dispatchEvent(new Event('resize'))
}

async function mountShell(): Promise<{ host: HTMLElement }> {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: PageStub, meta: { title: '测试页' } }],
  })
  await router.push('/workbench/today')
  await router.isReady()
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(AppShell)
  app.use(createPinia())
  app.use(router)
  app.mount(host)
  await nextTick()
  mounted = { app, host }
  return { host }
}

/** 状态变更 → 渲染 → watcher 里的 nextTick 回调 */
async function flush(): Promise<void> {
  await nextTick()
  await nextTick()
}

function press(target: EventTarget, key: string, init: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init })
  target.dispatchEvent(event)
  return event
}

afterEach(() => {
  mounted?.app.unmount()
  mounted?.host.remove()
  mounted = null
  setViewport(1024)
  localStorage.clear()
  document.documentElement.removeAttribute('data-theme')
})

describe('AppShell 移动端抽屉键盘可用性（t772）', () => {
  it('320px：aria-expanded 同步，打开后焦点进入抽屉，Escape 关闭并归还焦点', async () => {
    setViewport(320)
    const { host } = await mountShell()
    const root = (): HTMLElement => host.querySelector('.app-shell') as HTMLElement
    const toggle = (): HTMLButtonElement => host.querySelector('.collapse-btn') as HTMLButtonElement
    const sidebar = (): HTMLElement => host.querySelector('#shell-sidebar') as HTMLElement

    expect(root().classList.contains('mobile'), '320px 未判成移动端').toBe(true)
    expect(toggle().getAttribute('aria-expanded')).toBe('false')
    expect(toggle().getAttribute('aria-controls')).toBe('shell-sidebar')

    toggle().focus()
    toggle().click()
    await flush()

    expect(root().classList.contains('drawer-open'), '点顶栏开关没打开抽屉').toBe(true)
    expect(toggle().getAttribute('aria-expanded')).toBe('true')
    expect(sidebar().contains(document.activeElement), '打开后焦点没有进入抽屉').toBe(true)

    press(document.activeElement ?? document, 'Escape')
    await flush()

    expect(root().classList.contains('drawer-open'), 'Escape 没关闭抽屉').toBe(false)
    expect(toggle().getAttribute('aria-expanded')).toBe('false')
    expect(document.activeElement, '关闭后焦点没有回到顶栏开关').toBe(toggle())
  })

  it('320px：抽屉打开时 Tab 与 Shift+Tab 都不逃出抽屉', async () => {
    setViewport(320)
    const { host } = await mountShell()
    const toggle = host.querySelector('.collapse-btn') as HTMLButtonElement
    toggle.click()
    await flush()

    const sidebar = host.querySelector('#shell-sidebar') as HTMLElement
    const focusables = (): HTMLElement[] => Array.from(sidebar.querySelectorAll<HTMLElement>(FOCUSABLE))
    const items = focusables()
    expect(items.length).toBeGreaterThan(1)
    const first = items[0]
    const last = items[items.length - 1]

    last.focus()
    press(last, 'Tab')
    expect(document.activeElement, 'Tab 从最后一项逃出了抽屉').toBe(first)

    press(first, 'Tab', { shiftKey: true })
    expect(document.activeElement, 'Shift+Tab 从第一项逃出了抽屉').toBe(last)
  })

  it('320px：抽屉关闭时侧栏 inert，打开后移除；桌面端不 inert', async () => {
    setViewport(320)
    const { host } = await mountShell()
    const toggle = host.querySelector('.collapse-btn') as HTMLButtonElement
    const sidebar = (): HTMLElement => host.querySelector('#shell-sidebar') as HTMLElement

    expect(sidebar().hasAttribute('inert'), '关闭的抽屉仍可被 Tab 进入').toBe(true)
    toggle.click()
    await flush()
    expect(sidebar().hasAttribute('inert')).toBe(false)
    toggle.click()
    await flush()
    expect(sidebar().hasAttribute('inert')).toBe(true)

    setViewport(1280)
    await flush()
    expect(sidebar().hasAttribute('inert'), '桌面端侧栏不该 inert').toBe(false)
  })
})
