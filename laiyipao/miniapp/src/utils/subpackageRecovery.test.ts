// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 分包加载失败兜底（t104）。
 *
 * 复现方式：按 Vite 预加载助手的真实行为派发可取消的 `vite:preloadError`
 * （payload 为浏览器动态 import 失败的原始错误）。不伪造成功：
 * 重试分支要求 fetch 真返回 ok 才会 reload。
 */
import { describe, it, expect, vi, afterEach } from 'vitest'
import { installSubpackageRecovery, extractFailedResource, isChunkLoadError } from './subpackageRecovery'

const SHOP_CHUNK = 'https://h5.example/assets/subPackages-extra-pages-shop-shop.BP4Sdp8t.js'

function dispatchPreloadError(error: unknown): Event {
  const event = new Event('vite:preloadError', { cancelable: true }) as Event & { payload: unknown }
  event.payload = error
  window.dispatchEvent(event)
  return event
}

const flush = () => new Promise((resolve) => setTimeout(resolve, 0))

let uninstall: (() => void) | null = null

afterEach(() => {
  uninstall?.()
  uninstall = null
})

describe('subpackageRecovery 分包加载失败兜底', () => {
  it('基线：未安装兜底时事件不会被取消（错误继续抛出）', () => {
    const event = dispatchPreloadError(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))
    expect(event.defaultPrevented).toBe(false)
  })

  it('chunk 错误 → 取消事件并提示；重试只重新拉失败分包，成功后重载', async () => {
    const showModal = vi.fn(() => Promise.resolve(true))
    const fetchResource = vi.fn(() => Promise.resolve(true))
    const reload = vi.fn()
    const reLaunch = vi.fn()
    uninstall = installSubpackageRecovery({ showModal, fetchResource, reload, reLaunch })
    const event = dispatchPreloadError(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))
    expect(event.defaultPrevented).toBe(true)
    await flush()
    expect(showModal).toHaveBeenCalledWith(expect.objectContaining({ confirmText: '重试', cancelText: '返回首页' }))
    expect(fetchResource).toHaveBeenCalledWith(SHOP_CHUNK)
    expect(reload).toHaveBeenCalledTimes(1)
    expect(reLaunch).not.toHaveBeenCalled()
  })

  it('重试仍失败 → 终态提示，只能返回首页', async () => {
    const showModal = vi.fn(() => Promise.resolve(true))
    const fetchResource = vi.fn(() => Promise.resolve(false))
    const reload = vi.fn()
    const reLaunch = vi.fn()
    uninstall = installSubpackageRecovery({ showModal, fetchResource, reload, reLaunch })
    dispatchPreloadError(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))
    await flush()
    expect(showModal).toHaveBeenLastCalledWith(expect.objectContaining({ showCancel: false, confirmText: '返回首页' }))
    expect(reload).not.toHaveBeenCalled()
    expect(reLaunch).toHaveBeenCalledWith('/pages/index/index')
  })

  it('用户点「返回首页」→ 直接回首页，不重拉资源', async () => {
    const showModal = vi.fn(() => Promise.resolve(false))
    const fetchResource = vi.fn(() => Promise.resolve(true))
    const reLaunch = vi.fn()
    uninstall = installSubpackageRecovery({ showModal, fetchResource, reload: vi.fn(), reLaunch })
    dispatchPreloadError(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))
    await flush()
    expect(fetchResource).not.toHaveBeenCalled()
    expect(reLaunch).toHaveBeenCalledWith('/pages/index/index')
  })

  it('非 chunk 错误不误捕获：不取消、不弹窗', async () => {
    const showModal = vi.fn(() => Promise.resolve(true))
    uninstall = installSubpackageRecovery({ showModal, fetchResource: vi.fn(), reload: vi.fn(), reLaunch: vi.fn() })
    const event = dispatchPreloadError(new Error('boom'))
    await flush()
    expect(event.defaultPrevented).toBe(false)
    expect(showModal).not.toHaveBeenCalled()
  })

  it('同时失败多个资源 → 只弹一次，重试全部重拉', async () => {
    const showModal = vi.fn(() => Promise.resolve(true))
    const fetchResource = vi.fn(() => Promise.resolve(true))
    const reload = vi.fn()
    uninstall = installSubpackageRecovery({ showModal, fetchResource, reload, reLaunch: vi.fn() })
    dispatchPreloadError(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))
    dispatchPreloadError(new Error('Unable to preload CSS for /assets/shop-DfKWRSZ_.css'))
    await flush()
    expect(showModal).toHaveBeenCalledTimes(1)
    expect(fetchResource).toHaveBeenCalledWith(SHOP_CHUNK)
    expect(fetchResource).toHaveBeenCalledWith('/assets/shop-DfKWRSZ_.css')
    expect(reload).toHaveBeenCalledTimes(1)
  })

  it('chunk 错误但取不到地址（Loading chunk failed）→ 确认后直接重载', async () => {
    const showModal = vi.fn(() => Promise.resolve(true))
    const fetchResource = vi.fn(() => Promise.resolve(true))
    const reload = vi.fn()
    uninstall = installSubpackageRecovery({ showModal, fetchResource, reload, reLaunch: vi.fn() })
    dispatchPreloadError(new Error('Loading chunk 42 failed'))
    await flush()
    expect(fetchResource).not.toHaveBeenCalled()
    expect(reload).toHaveBeenCalledTimes(1)
  })

  it('重复安装只有一个监听；卸载后不再拦截', async () => {
    const showModal = vi.fn(() => Promise.resolve(false))
    const first = installSubpackageRecovery({ showModal, fetchResource: vi.fn(), reload: vi.fn(), reLaunch: vi.fn() })
    const second = installSubpackageRecovery({ showModal, fetchResource: vi.fn(), reload: vi.fn(), reLaunch: vi.fn() })
    expect(second).toBe(first)
    const event = dispatchPreloadError(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))
    await flush()
    expect(showModal).toHaveBeenCalledTimes(1)
    first()
    const after = dispatchPreloadError(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))
    expect(event.defaultPrevented).toBe(true)
    expect(after.defaultPrevented).toBe(false)
  })

  it('extractFailedResource / isChunkLoadError 解析', () => {
    expect(extractFailedResource(new Error(`Failed to fetch dynamically imported module: ${SHOP_CHUNK}`))).toBe(SHOP_CHUNK)
    expect(extractFailedResource(new Error('Unable to preload CSS for /assets/a.css'))).toBe('/assets/a.css')
    expect(extractFailedResource(new Error('Loading chunk 9 failed'))).toBe('')
    expect(extractFailedResource(new Error('other'))).toBeNull()
    expect(isChunkLoadError(new Error('Importing a module script failed.'))).toBe(true)
  })
})
