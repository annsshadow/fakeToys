// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t1030 · 命令面板重复打开会泄漏焦点陷阱。
 *
 * openCommandPalette() 没有「已打开」守卫：每调用一次就 installFocusTrap() 一次，
 * 但只保留最新句柄。旧陷阱的 document keydown 监听永远不会被释放，命令面板关闭后
 * 它仍在拦截 Tab（对已卸载的 root 调用 preventDefault + focus），于是整个应用
 * 的 Tab 键失效。这里真挂载 AppShell，走「Ctrl+K 打开 → Ctrl+K 让焦点逃到背景搜索框
 * → 再 Ctrl+K 重复打开 → Esc 关闭 → Tab」的真实路径。
 */
// @vitest-environment jsdom
import { createPinia } from 'pinia'
import { afterEach, describe, expect, it } from 'vitest'
import { createApp, nextTick, type App as VueApp } from 'vue'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'
import AppShell from './AppShell.vue'

let mounted: { app: VueApp; host: HTMLElement } | null = null

async function mountShell(path = '/workbench/today'): Promise<{ host: HTMLElement; router: Router }> {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/:pathMatch(.*)*', component: { render: () => null }, meta: { title: '测试页' } }],
  })
  await router.push(path)
  await router.isReady()
  const host = document.createElement('div')
  document.body.appendChild(host)
  const app = createApp(AppShell)
  app.use(createPinia())
  app.use(router)
  app.mount(host)
  await nextTick()
  mounted = { app, host }
  return { host, router }
}

function pressKey(target: Element, key: string, init: KeyboardEventInit = {}): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key, bubbles: true, cancelable: true, ...init })
  target.dispatchEvent(event)
  return event
}

afterEach(() => {
  mounted?.app.unmount()
  mounted?.host.remove()
  mounted = null
  localStorage.clear()
})

describe('AppShell 命令面板快捷键（t1030）', () => {
  it('面板已打开时再按 Ctrl+K 不得重复安装焦点陷阱：关闭后 Tab 必须恢复正常', async () => {
    const { host } = await mountShell()
    const search = host.querySelector('[data-oa-global-search]') as HTMLInputElement
    search.focus()

    // 第一次打开。
    pressKey(search, 'k', { ctrlKey: true })
    await nextTick()
    expect(host.querySelector('[data-testid="command-palette"]'), '命令面板应已打开').not.toBeNull()
    const paletteInput = host.querySelector('[data-oa-command-search]') as HTMLInputElement
    expect(paletteInput).not.toBeNull()

    // 焦点在面板内时按 Ctrl+K：全局快捷键会把焦点抢回背景搜索框（焦点逃逸）。
    paletteInput.focus()
    pressKey(paletteInput, 'k', { ctrlKey: true })
    await nextTick()

    // 背景搜索框上的第二次 Ctrl+K 再次调用 openCommandPalette（旧陷阱被覆盖而未释放）。
    pressKey(search, 'k', { ctrlKey: true })
    await nextTick()

    // Esc 只释放最新一个陷阱。
    pressKey(paletteInput, 'Escape')
    await nextTick()
    expect(host.querySelector('[data-testid="command-palette"]'), 'Esc 应关闭命令面板').toBeNull()

    const tab = pressKey(document.body, 'Tab')
    expect(tab.defaultPrevented, '命令面板关闭后 Tab 不得再被幽灵陷阱拦截').toBe(false)
  })
})
