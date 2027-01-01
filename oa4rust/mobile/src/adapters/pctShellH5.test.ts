// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { installMobilePctShell } from './pctShellH5'

function stubHost(embedded: boolean) {
  const parent = embedded ? { postMessage: vi.fn(), location: { origin: location.origin } } : window
  Object.defineProperty(window, 'parent', { value: parent, configurable: true })
  return (embedded ? parent : { postMessage: vi.fn() }) as { postMessage: ReturnType<typeof vi.fn> }
}

function emit(data: Record<string, unknown>, source: unknown) {
  window.dispatchEvent(new MessageEvent('message', { origin: location.origin, source: source as MessageEventSource | null, data }))
}

function msg(type: string, payload: Record<string, unknown>, id = `shell-${type}-${Math.random()}`) {
  return { protocol: 'pct-shell', version: 1, type, id, payload }
}

describe('oa4rust H5 pct-shell 薄适配器', () => {
  let cleanup: (() => void) | undefined

  beforeEach(() => {
    localStorage.clear()
    document.documentElement.removeAttribute('data-pct-theme')
    document.documentElement.removeAttribute('data-pct-scene')
    document.documentElement.removeAttribute('data-pct-paused')
    document.documentElement.dataset.theme = 'light'
    document.body.innerHTML = ''
    vi.stubGlobal('uni', { $emit: vi.fn() })
  })

  afterEach(() => {
    cleanup?.()
    cleanup = undefined
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('独立运行：读取主壳存储主题，标注页面根节点，不注入返回主壳入口', () => {
    localStorage.setItem('pct-theme', 'dark')
    const parent = stubHost(false)
    const page = document.createElement('uni-page-body')
    document.body.appendChild(page)
    cleanup = installMobilePctShell()
    expect(document.documentElement.dataset.pctTheme).toBe('dark')
    expect(document.documentElement.dataset.pctScene).toBe('oa')
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(page.dataset.pctTheme).toBe('dark')
    expect(page.dataset.pctScene).toBe('oa')
    expect(document.querySelector('.pct-back-to-shell')).toBeNull()
    expect(parent.postMessage).not.toHaveBeenCalled()
    expect(vi.mocked((globalThis as unknown as { uni: { $emit: ReturnType<typeof vi.fn> } }).uni.$emit)).toHaveBeenCalledWith('oa-theme-change', 'dark')
  })

  it('localStorage 不可用时回退到既有 data-theme 且 uni.$emit 缺省不报错', () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('denied') })
    vi.stubGlobal('uni', {})
    document.documentElement.dataset.theme = 'dark'
    stubHost(false)
    cleanup = installMobilePctShell()
    expect(document.documentElement.dataset.pctTheme).toBe('dark')
  })

  it('独立运行：读取主壳 JSON 存储格式，且 App.vue 默认 data-theme 不覆盖主壳主题', async () => {
    localStorage.setItem('pct-theme', JSON.stringify({ theme: 'dark', scene: 'oa', paused: false }))
    vi.stubGlobal('uni', { $emit: vi.fn(), getStorageSync: vi.fn(() => undefined) })
    stubHost(false)
    cleanup = installMobilePctShell()
    expect(document.documentElement.dataset.pctTheme).toBe('dark')
    expect(document.documentElement.dataset.pctScene).toBe('oa')
    document.documentElement.dataset.theme = 'light'
    await Promise.resolve()
    expect(document.documentElement.dataset.pctTheme).toBe('dark')
  })

  it('嵌入主壳：握手、主题同步、命令、返回主壳入口与既有主题反向同步', async () => {
    const parent = stubHost(true)
    cleanup = installMobilePctShell()
    expect(document.querySelector('a.pct-back-to-shell')).toMatchObject({ href: expect.stringMatching(/\/$/), textContent: '返回主壳' })
    expect(parent.postMessage.mock.calls[0]?.[0]).toMatchObject({ protocol: 'pct-shell', version: 1, type: 'pct:ready', payload: { appId: 'oa4rust-h5' } })

    emit(msg('pct:theme-sync', { theme: 'dark', paused: true }), parent)
    expect(document.documentElement.dataset.pctTheme).toBe('dark')
    expect(document.documentElement.dataset.pctPaused).toBe('true')
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(parent.postMessage.mock.calls.at(-1)?.[0]).toMatchObject({ type: 'pct:theme-state', payload: { theme: 'dark', paused: true, appId: 'oa4rust-h5' } })

    // 重复/类型不符消息被忽略
    const before = parent.postMessage.mock.calls.length
    emit(msg('pct:theme-state', { theme: 'light' }), parent)
    emit(msg('pct:theme-sync', { theme: 'invalid' }), parent)
    expect(parent.postMessage.mock.calls.length).toBe(before)

    emit(msg('pct:command', { action: 'set-theme', value: 'light' }), parent)
    expect(document.documentElement.dataset.pctTheme).toBe('light')
    emit(msg('pct:command', { action: 'set-theme', value: 'bad' }), parent)
    expect(document.documentElement.dataset.pctTheme).toBe('light')
    emit(msg('pct:command', { action: 'toggle-pause' }), parent)
    expect(document.documentElement.dataset.pctPaused).toBeUndefined()
    emit(msg('pct:command', { action: 'toggle-pause' }), parent)
    expect(document.documentElement.dataset.pctPaused).toBe('true')
    emit(msg('pct:command', { action: 'open-command' }), parent)

    // App.vue 主题切换反向同步到主壳
    const mark = parent.postMessage.mock.calls.length
    document.documentElement.dataset.theme = 'dark'
    await Promise.resolve()
    expect(parent.postMessage.mock.calls.length).toBeGreaterThan(mark)
    expect(parent.postMessage.mock.calls.at(-1)?.[0]).toMatchObject({ type: 'pct:theme-state', payload: { theme: 'dark', appId: 'oa4rust-h5' } })

    // 新页面 uni-page-body 挂载后补挂 data-pct-*
    const page = document.createElement('uni-page-body')
    document.body.appendChild(page)
    await Promise.resolve()
    expect(page.dataset.pctTheme).toBe('dark')
    expect(page.dataset.pctScene).toBe('oa')
  })

  it('父窗口 location 不可读时按独立运行处理，不注入返回主壳入口', () => {
    const parent = {
      postMessage: vi.fn(),
      get location(): { origin: string } {
        throw new Error('cross-origin')
      },
    }
    Object.defineProperty(window, 'parent', { value: parent, configurable: true })
    cleanup = installMobilePctShell()
    expect(document.documentElement.dataset.pctEmbedded).toBe('false')
    expect(document.querySelector('.pct-back-to-shell')).toBeNull()
  })

  it('H5 顶栏内联色随主题同步，不残留白底黑字', async () => {
    const head = document.createElement('div')
    head.className = 'uni-page-head'
    const title = document.createElement('span')
    title.className = 'uni-page-head__title'
    head.appendChild(title)
    document.body.appendChild(head)
    const parent = stubHost(true)
    cleanup = installMobilePctShell()
    expect(head.style.backgroundColor).toBe('rgb(255, 255, 255)')
    expect(head.style.color).toBe('rgb(0, 0, 0)')
    expect(title.style.color).toBe('rgb(0, 0, 0)')
    emit(msg('pct:command', { action: 'set-theme', value: 'dark' }), parent)
    await Promise.resolve()
    expect(head.style.backgroundColor).toBe('rgb(8, 11, 18)')
    expect(head.style.color).toBe('rgb(255, 255, 255)')
    expect(title.style.color).toBe('rgb(255, 255, 255)')
  })

  it('卸载时清理返回主壳入口', () => {
    stubHost(true)
    cleanup = installMobilePctShell()
    expect(document.querySelector('.pct-back-to-shell')).not.toBeNull()
    cleanup()
    cleanup = undefined
    expect(document.querySelector('.pct-back-to-shell')).toBeNull()
  })
})
