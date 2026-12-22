// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * H5 页面分包加载失败兜底（t104）。
 *
 * H5 构建会把每个页面拆成独立 chunk，路由用 defineAsyncComponent 懒加载。
 * chunk 404 / 断网时：
 * - Vite 的预加载助手在 window 上派发**可取消**的 `vite:preloadError`；
 * - Vue 的 async loader 会把 rejected promise 缓存住（失败后不会重新 import），
 *   所以同一次会话里「再点一次」不会重新拉取分包，只能重新拉资源后重载文档或回首页。
 *
 * 这里只拦真正的 chunk 加载错误；其它错误保持原样抛出，避免吞错。
 */

const CHUNK_ERROR =
  /Failed to fetch dynamically imported module|error loading dynamically imported module|Importing a module script failed|Unable to preload CSS for|Loading chunk [\w-]+ failed/i
const RESOURCE_URL = /(https?:\/\/[^\s'"()]+|\/[^\s'"()]+\.(?:js|css))/i

export interface RecoveryModalOptions {
  title: string
  content: string
  confirmText?: string
  cancelText?: string
  showCancel?: boolean
}

export interface SubpackageRecoveryDeps {
  /** 返回 true 表示用户点了确认。 */
  showModal?: (options: RecoveryModalOptions) => Promise<boolean>
  reLaunch?: (url: string) => void
  reload?: () => void
  /** 只重新拉取失败资源；true 表示该资源现在可取到。 */
  fetchResource?: (url: string) => Promise<boolean>
}

const HOME = '/pages/index/index'

let activeUninstall: (() => void) | null = null

function messageOf(error: unknown): string {
  if (error instanceof Error) return error.message
  return typeof error === 'string' ? error : ''
}

export function isChunkLoadError(error: unknown): boolean {
  return CHUNK_ERROR.test(messageOf(error))
}

/** 从错误信息里取出失败资源地址；匹配到 chunk 错误但没有地址时返回空串。 */
export function extractFailedResource(error: unknown): string | null {
  const message = messageOf(error)
  if (!CHUNK_ERROR.test(message)) return null
  const match = message.match(RESOURCE_URL)
  return match ? match[1] : ''
}

function defaultShowModal(options: RecoveryModalOptions): Promise<boolean> {
  return new Promise((resolve) => {
    uni.showModal({
      ...options,
      success: (res) => resolve(!!res.confirm),
      fail: () => resolve(false),
    })
  })
}

function defaultFetchResource(url: string): Promise<boolean> {
  if (typeof fetch !== 'function') return Promise.resolve(true)
  return fetch(url, { cache: 'reload' })
    .then((res) => res.ok)
    .catch(() => false)
}

export function installSubpackageRecovery(deps: SubpackageRecoveryDeps = {}): () => void {
  if (typeof window === 'undefined' || typeof window.addEventListener !== 'function') {
    return () => {}
  }
  if (activeUninstall) return activeUninstall

  const showModal = deps.showModal ?? defaultShowModal
  const reLaunch = deps.reLaunch ?? ((url: string) => uni.reLaunch({ url }))
  const reload = deps.reload ?? (() => window.location.reload())
  const fetchResource = deps.fetchResource ?? defaultFetchResource
  const failed = new Set<string>()
  let prompting = false

  const goHome = () => reLaunch(HOME)

  async function drain() {
    if (prompting) return
    prompting = true
    try {
      const confirmed = await showModal({
        title: '页面加载失败',
        content: '网络不稳定，页面资源没有加载成功。可以重试，或先返回首页。',
        confirmText: '重试',
        cancelText: '返回首页',
      })
      if (!confirmed) {
        goHome()
        return
      }
      const targets = [...failed]
      failed.clear()
      const ok =
        targets.length === 0
          ? true
          : (await Promise.all(targets.map((url) => fetchResource(url)))).every(Boolean)
      if (ok) {
        // 资源已重新可取：重载文档让路由重新 import（hash 路由会回到原页面）。
        reload()
        return
      }
      await showModal({
        title: '仍然无法加载',
        content: '请检查网络连接后返回首页重试。',
        showCancel: false,
        confirmText: '返回首页',
      })
      goHome()
    } finally {
      prompting = false
    }
  }

  const onPreloadError = (event: Event) => {
    const payload = (event as Event & { payload?: unknown }).payload
    if (!isChunkLoadError(payload)) return
    event.preventDefault()
    const url = extractFailedResource(payload)
    if (url) failed.add(url)
    void drain()
  }

  window.addEventListener('vite:preloadError', onPreloadError)
  const uninstall = () => {
    window.removeEventListener('vite:preloadError', onPreloadError)
    activeUninstall = null
  }
  activeUninstall = uninstall
  return uninstall
}
