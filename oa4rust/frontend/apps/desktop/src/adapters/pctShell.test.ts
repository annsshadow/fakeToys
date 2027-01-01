// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { type ThemeProviderLike, installDesktopPctShell } from './pctShell'

function stubHost(embedded: boolean) {
  const parent = { postMessage: vi.fn(), location: { origin: location.origin } }
  Object.defineProperty(window, 'parent', { value: embedded ? parent : window, configurable: true })
  return parent
}

function emit(data: Record<string, unknown>, source: unknown) {
  window.dispatchEvent(new MessageEvent('message', { origin: location.origin, source: source as MessageEventSource | null, data }))
}

function msg(type: string, payload: Record<string, unknown>, id = `shell-${type}-${Math.random()}`) {
  return { protocol: 'pct-shell', version: 1, type, id, payload }
}

describe('oa4rust PC pct-shell 薄适配器', () => {
  let cleanup: (() => void) | undefined
  let provider: ThemeProviderLike & { setTheme: ReturnType<typeof vi.fn> }
  let router: { push: ReturnType<typeof vi.fn> }

  beforeEach(() => {
    document.documentElement.removeAttribute('data-pct-theme')
    document.documentElement.removeAttribute('data-pct-paused')
    document.documentElement.removeAttribute('data-pct-scene')
    document.documentElement.dataset.theme = 'dark'
    document.body.innerHTML = ''
    provider = { theme: { value: 'dark' }, setTheme: vi.fn((t: 'dark' | 'light') => {
      provider.theme.value = t
      document.documentElement.dataset.theme = t
    }) } as unknown as ThemeProviderLike & { setTheme: ReturnType<typeof vi.fn> }
    router = { push: vi.fn() }
  })

  afterEach(() => {
    cleanup?.()
    cleanup = undefined
  })

  it('独立运行：初始化 data-pct-*，不向父窗口发送 ready', () => {
    const parent = stubHost(false)
    cleanup = installDesktopPctShell(provider, router as never)
    expect(document.documentElement.dataset.pctTheme).toBe('dark')
    expect(document.documentElement.dataset.pctScene).toBe('oa')
    expect(parent.postMessage).not.toHaveBeenCalled()
  })

  it('嵌入主壳：握手、主题同步、导航与命令转发', () => {
    const parent = stubHost(true)
    cleanup = installDesktopPctShell(provider, router as never)
    const ready = parent.postMessage.mock.calls[0]?.[0]
    expect(ready).toMatchObject({ protocol: 'pct-shell', version: 1, type: 'pct:ready', payload: { appId: 'oa4rust' } })

    emit(msg('pct:theme-sync', { theme: 'light', scene: 'oa', paused: true }), parent)
    expect(provider.setTheme).toHaveBeenCalledWith('light')
    expect(document.documentElement.dataset.pctTheme).toBe('light')
    expect(document.documentElement.dataset.pctPaused).toBe('true')
    expect(parent.postMessage.mock.calls.at(-1)?.[0]).toMatchObject({ type: 'pct:theme-state', payload: { theme: 'light', scene: 'oa', paused: true, appId: 'oa4rust' } })

    emit(msg('pct:navigate', { path: '/workbench/today' }), parent)
    expect(router.push).toHaveBeenCalledWith('/workbench/today')
    emit(msg('pct:navigate', { path: '//evil.example' }), parent)
    expect(router.push).toHaveBeenCalledTimes(1)

    emit(msg('pct:command', { action: 'set-theme', value: 'dark' }), parent)
    expect(document.documentElement.dataset.pctTheme).toBe('dark')
    emit(msg('pct:command', { action: 'toggle-pause' }), parent)
    expect(document.documentElement.dataset.pctPaused).toBeUndefined()
    emit(msg('pct:command', { action: 'toggle-pause' }), parent)
    expect(document.documentElement.dataset.pctPaused).toBe('true')

    const event = new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, cancelable: true })
    window.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
    expect(parent.postMessage.mock.calls.at(-1)?.[0]).toMatchObject({ type: 'pct:command', payload: { action: 'open-command' } })
  })

  it('既有 data-theme 变更反向同步 pct 主题并上报主壳', async () => {
    const parent = stubHost(true)
    cleanup = installDesktopPctShell(provider, router as never)
    const before = parent.postMessage.mock.calls.length
    document.documentElement.dataset.theme = 'light'
    await Promise.resolve()
    expect(document.documentElement.dataset.pctTheme).toBe('light')
    expect(parent.postMessage.mock.calls.length).toBeGreaterThan(before)
    expect(parent.postMessage.mock.calls.at(-1)?.[0]).toMatchObject({ type: 'pct:theme-state', payload: { theme: 'light', appId: 'oa4rust' } })
  })

  it('模态框打开时不劫持 Ctrl+K', () => {
    const parent = stubHost(true)
    cleanup = installDesktopPctShell(provider, router as never)
    const dialog = document.createElement('div')
    dialog.setAttribute('role', 'dialog')
    dialog.setAttribute('aria-modal', 'true')
    dialog.setAttribute('tabindex', '-1')
    document.body.appendChild(dialog)
    dialog.focus()
    const before = parent.postMessage.mock.calls.length
    const event = new KeyboardEvent('keydown', { key: 'K', metaKey: true, cancelable: true })
    window.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(false)
    expect(parent.postMessage.mock.calls.length).toBe(before)
  })
})
