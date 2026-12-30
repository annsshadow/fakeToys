// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * oa4rust H5 薄适配器：统一 GLASS 主题（H5 安全子集）与 pct-shell v1 同步。
 * App.vue 的 oa_theme / data-theme 与页面导航条仍是既有真源，此处只做双向同步、
 * 页面根节点 data-pct-* 标注，以及嵌入主壳时的「返回主壳」入口。
 */
import PctTheme, { type PctThemeMode } from '@shared-pc/theme'
// @ts-ignore -- 共享包为零依赖 ES2020 JS，无 TS 声明
import { mountPctH5Topbar } from '../../../../packages/shared-pc-theme/fx/h5-topbar.js'

const APP_ID = 'oa4rust-h5'
const SCENE = 'oa' as const
const THEME_EVENT = 'oa-theme-change'

function isTheme(value: unknown): value is PctThemeMode {
  return value === 'dark' || value === 'light'
}

function setPageRoots(theme: PctThemeMode, pctTheme: string): void {
  document.querySelectorAll('uni-page-body').forEach((el) => {
    const node = el as HTMLElement
    node.classList.add('pct-ui')
    node.dataset.theme = theme
    node.dataset.pctTheme = pctTheme
    node.dataset.pctScene = SCENE
  })
}

export function installMobilePctShell(): () => void {
  const root = document.documentElement
  const hasParent = window.parent !== window
  let sameOriginParent = true
  try {
    sameOriginParent = !hasParent || window.parent.location.origin === location.origin
  } catch {
    sameOriginParent = false
  }
  // 仅同源 iframe 视作主壳嵌入态；首帧前写入以驱动去重样式。
  const embedded = hasParent && sameOriginParent
  root.dataset.pctEmbedded = embedded ? 'true' : 'false'

  let stored: string | null = null
  try {
    stored = localStorage.getItem(PctTheme.STORAGE_KEY)
  } catch {
    stored = null
  }
  let storedTheme: string | null = null
  if (stored) {
    try {
      const parsed = JSON.parse(stored)
      if (parsed && typeof parsed === 'object') storedTheme = parsed.theme
    } catch {
      storedTheme = stored
    }
  }
  const initial: PctThemeMode = isTheme(storedTheme)
    ? storedTheme
    : isTheme(root.dataset.pctTheme)
      ? root.dataset.pctTheme
      : root.dataset.theme === 'light'
        ? 'light'
        : 'dark'
  // 主壳存储存在时即权威；App.vue onLaunch 未读到 oa_theme 会把 data-theme 重置为 light，
  // 不能让它覆盖主壳主题（用户在「我的」切换主题会写 oa_theme，届时才允许反向同步）。
  const shellTheme: PctThemeMode | null = isTheme(storedTheme) ? storedTheme : null
  function hasLegacyTheme(): boolean {
    try {
      const uni = (globalThis as { uni?: { getStorageSync?: (key: string) => unknown } }).uni
      return isTheme(uni?.getStorageSync?.('oa_theme'))
    } catch {
      return false
    }
  }

  // 通知 App.vue 既有 applyTheme：同步 data-theme 与 H5 导航条内联色。
  function emitLegacyTheme(theme: PctThemeMode): void {
    const uni = (globalThis as { uni?: { $emit?: (event: string, value: unknown) => void } }).uni
    if (typeof uni?.$emit === 'function') uni.$emit(THEME_EVENT, theme)
    // createApp() 先于 App.vue onLaunch 注册 uni.$on，首次 emit 会被错过；
    // 直接同步 uni-page-head 内联色，避免 H5 顶部残留白底黑字（与 App.vue NAV_BAR_COLORS 同值）。
    if (typeof document === 'undefined') return
    const head = document.querySelector('.uni-page-head')
    if (!(head instanceof HTMLElement)) return
    const frontColor = theme === 'dark' ? '#ffffff' : '#000000'
    const backgroundColor = theme === 'dark' ? '#080b12' : '#ffffff'
    if (head.style.backgroundColor !== backgroundColor) head.style.backgroundColor = backgroundColor
    if (head.style.color !== frontColor) head.style.color = frontColor
    head.querySelectorAll<HTMLElement>('.uni-page-head__title').forEach((title) => {
      if (title.style.color !== frontColor) title.style.color = frontColor
    })
  }

  function applyAll(theme: PctThemeMode, paused?: boolean): void {
    root.dataset.theme = theme
    emitLegacyTheme(theme)
    const state = PctTheme.applyTheme(root, { theme, scene: SCENE, paused })
    setPageRoots(state.theme ?? theme, state.theme ?? theme)
  }

  applyAll(initial, false)

  // H5 统一顶栏（与 laiyipao-h5 共用共享包）：品牌名 + 主题切换 + 返回
  const topbar = mountPctH5Topbar({
    appId: APP_ID,
    title: '',
    scene: SCENE,
    back: true,
    noCss: true,
    noThemeInit: true,
  }) as { dispose: () => void } | null

  let lastSent: PctThemeMode | null = null
  const sync = PctTheme.createThemeSync({
    root,
    expectedOrigin: location.origin,
    expectedSource: embedded ? window.parent : null,
    target: embedded ? window.parent : undefined,
    appId: APP_ID,
    onTheme: (payload, type) => {
      if (type !== 'pct:theme-sync' || !isTheme(payload.theme)) return
      lastSent = payload.theme
      applyAll(payload.theme, typeof payload.paused === 'boolean' ? payload.paused : undefined)
      sync.sendThemeState({ ...PctTheme.readTheme(root), appId: APP_ID })
    },
    onCommand: (payload) => {
      if (payload.action === 'set-theme' && isTheme(payload.value)) {
        lastSent = payload.value
        applyAll(payload.value)
      } else if (payload.action === 'toggle-pause') {
        PctTheme.applyTheme(root, { paused: !PctTheme.readTheme(root).paused })
      }
    },
  })

  // App.vue 主题切换（含 oa_theme 存储/系统偏好）反向同步到 data-pct-* 与主壳。
  const rootObserver = new MutationObserver(() => {
    if (shellTheme && !hasLegacyTheme()) {
      if (document.documentElement.dataset.theme !== shellTheme) applyAll(shellTheme)
      return
    }
    const theme: PctThemeMode = root.dataset.theme === 'dark' ? 'dark' : 'light'
    const state = PctTheme.applyTheme(root, { theme, scene: SCENE })
    setPageRoots(theme, state.theme ?? theme)
    if (embedded && lastSent !== theme) {
      lastSent = theme
      sync.sendThemeState({ ...state, appId: APP_ID })
    }
  })
  rootObserver.observe(root, { attributes: true, attributeFilter: ['data-theme'] })

  // H5 每个页面有独立 uni-page-body：新增/切换时补挂 data-pct-*。
  const bodyObserver = new MutationObserver(() => {
    const state = PctTheme.readTheme(root)
    setPageRoots(state.theme ?? 'light', state.theme ?? 'light')
  })
  if (document.body) bodyObserver.observe(document.body, { childList: true, subtree: true })

  let backLink: HTMLAnchorElement | null = null
  if (embedded) {
    backLink = document.createElement('a')
    backLink.className = 'pct-back-to-shell'
    backLink.href = '/'
    backLink.textContent = '返回主壳'
    backLink.setAttribute('aria-label', '返回统一主壳')
    // 主壳 frame toolbar 已有返回入口；DOM 保留供握手契约校验，视觉与焦点均关闭。
    backLink.inert = true
    backLink.setAttribute('aria-hidden', 'true')
    document.body.appendChild(backLink)
    sync.sendReady({ appId: APP_ID })
  }

  return () => {
    rootObserver.disconnect()
    bodyObserver.disconnect()
    backLink?.remove()
    topbar?.dispose()
    sync.destroy()
  }
}
