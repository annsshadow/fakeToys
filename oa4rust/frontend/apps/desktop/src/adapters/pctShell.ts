// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * oa4rust PC 子应用薄适配器：统一 GLASS 主题与 pct-shell v1 主壳同步。
 * 既有 themeProvider（data-theme / meta theme-color / localStorage）仍是唯一业务真源，
 * 公共层只读反向别名（见 styles/pct-bridge.css），不改路由 base 与渲染契约。
 */
import PctTheme, { type PctThemeMode } from '@shared-pc/theme'
import type { Router } from 'vue-router'

const APP_ID = 'oa4rust'
const SCENE = 'oa' as const

export interface ThemeProviderLike {
  theme: { value: PctThemeMode }
  setTheme(theme: PctThemeMode): void
}

function isTheme(value: unknown): value is PctThemeMode {
  return value === 'dark' || value === 'light'
}

export function installDesktopPctShell(themeProvider: ThemeProviderLike, router: Router): () => void {
  const root = document.documentElement
  const readLegacyTheme = (): PctThemeMode => (root.dataset.theme === 'dark' ? 'dark' : 'light')
  const embedded = window.parent !== window
  // 嵌入统一主壳的唯一样式开关：仅同源 iframe 生效，首帧渲染前同步写入避免双层壳闪烁。
  let sameOriginParent = true
  try {
    sameOriginParent = !embedded || window.parent.location.origin === location.origin
  } catch {
    sameOriginParent = false
  }
  const shellEmbedded = embedded && sameOriginParent
  root.dataset.pctEmbedded = shellEmbedded ? 'true' : 'false'
  PctTheme.applyTheme(root, { theme: readLegacyTheme(), scene: SCENE, paused: false })

  let lastReported: PctThemeMode = PctTheme.readTheme(root).theme ?? 'dark'

  const sync = PctTheme.createThemeSync({
    root,
    expectedOrigin: location.origin,
    expectedSource: shellEmbedded ? window.parent : null,
    target: shellEmbedded ? window.parent : undefined,
    appId: APP_ID,
    onTheme: (payload, type) => {
      if (type !== 'pct:theme-sync' || !isTheme(payload.theme)) return
      lastReported = payload.theme
      if (themeProvider.theme.value !== payload.theme) themeProvider.setTheme(payload.theme)
      PctTheme.applyTheme(root, { theme: payload.theme, scene: SCENE, paused: typeof payload.paused === 'boolean' ? payload.paused : undefined })
      sync.sendThemeState({ ...PctTheme.readTheme(root), appId: APP_ID })
    },
    onNavigate: (payload) => {
      const path = typeof payload.path === 'string' ? payload.path : ''
      if (path.startsWith('/') && !path.startsWith('//')) void router.push(path)
    },
    onCommand: (payload) => {
      const value = payload.value ?? payload.theme
      if (payload.action === 'set-theme' && isTheme(value)) {
        lastReported = value
        if (themeProvider.theme.value !== value) themeProvider.setTheme(value)
        PctTheme.applyTheme(root, { theme: value, scene: SCENE })
      } else if (payload.action === 'toggle-pause') {
        PctTheme.applyTheme(root, { paused: !PctTheme.readTheme(root).paused })
      }
      // open-command / switch-app 由主壳统一处理，子应用不重复实现命令面板。
    },
  })

  // 既有 themeProvider 在独立运行/跨标签页存储同步时会改 data-theme：同步回 data-pct-*。
  const observer = new MutationObserver(() => {
    const theme = readLegacyTheme()
    if (PctTheme.readTheme(root).theme !== theme) PctTheme.applyTheme(root, { theme, scene: SCENE })
    if (shellEmbedded && lastReported !== theme) {
      lastReported = theme
      sync.sendThemeState({ ...PctTheme.readTheme(root), appId: APP_ID })
    }
  })
  observer.observe(root, { attributes: true, attributeFilter: ['data-theme'] })

  // 嵌入主壳时，⌘/Ctrl+K 交给统一命令面板；独立运行仍由 installGlobalSearchShortcut 处理。
  function onKeyDown(e: KeyboardEvent): void {
    if (!shellEmbedded || e.defaultPrevented || e.altKey || e.shiftKey) return
    if (e.key !== 'k' && e.key !== 'K') return
    if (!e.ctrlKey && !e.metaKey) return
    const active = document.activeElement
    if (active instanceof Element && active.closest('[role="dialog"][aria-modal="true"]')) return
    e.preventDefault()
    e.stopPropagation()
    sync.send('pct:command', { action: 'open-command' })
  }
  window.addEventListener('keydown', onKeyDown, true)

  if (shellEmbedded) sync.sendReady({ appId: APP_ID })

  return () => {
    observer.disconnect()
    window.removeEventListener('keydown', onKeyDown, true)
    sync.destroy()
  }
}
