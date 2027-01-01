// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * laiyipao miniapp H5 统一 GLASS 薄适配器（pct-shell v1）。
 *
 * 仅 H5 编译产物生效：读取同源 localStorage["pct-theme"]，在 <html> 同步写
 * data-pct-theme / data-pct-paused / data-pct-scene="game"；iframe 挂载时复用
 * pct-shell v1 协议；提供「返回主壳」同源入口。不注入 PC 专属玻璃层，
 * 不改动 tokens.css 版本、common.css 与 uni-app 页面栈。
 */
// @ts-ignore -- 共享包为零依赖 ES2020 JS，无 TS 声明；仅取 globalThis.PctTheme
import '../../../../packages/shared-pc-theme/theme-init.js'
// @ts-ignore -- 共享包为零依赖 ES2020 JS，无 TS 声明
import { mountPctH5Topbar, disposePctH5Topbar } from '../../../../packages/shared-pc-theme/fx/h5-topbar.js'

export type PctMode = 'dark' | 'light'
export type PctScene = 'oa' | 'game' | 'ai'

export interface PctThemeState {
  theme: PctMode
  scene: PctScene
  paused: boolean
}

export interface PctEnvelope {
  protocol: 'pct-shell'
  version: 1
  type: 'pct:ready' | 'pct:theme-sync' | 'pct:theme-state' | 'pct:navigate' | 'pct:command'
  id: string
  payload: Record<string, unknown>
}

export interface PctSyncHandle {
  send: (type: PctEnvelope['type'], payload?: Record<string, unknown>) => PctEnvelope | null
  sendReady: (payload?: Record<string, unknown>) => PctEnvelope | null
  sendThemeState: (payload?: Record<string, unknown>) => PctEnvelope | null
  destroy: () => void
}

interface PctThemeApi {
  PROTOCOL: 'pct-shell'
  VERSION: 1
  STORAGE_KEY: string
  THEMES: PctMode[]
  SCENES: PctScene[]
  applyTheme: (root: Element, opts?: Partial<PctThemeState>) => PctThemeState
  readTheme: (root: Element) => PctThemeState
  prefersReducedMotion: () => boolean
  prefersReducedTransparency: () => boolean
  supportsBackdropFilter: () => boolean
  createThemeSync: (opts: {
    root?: Element
    target?: Window | null
    appId?: string
    expectedOrigin?: string
    expectedSource?: Window | null
    applyTheme?: boolean
    onTheme?: (payload: Record<string, unknown>, type: string) => void
    onReady?: (payload: Record<string, unknown>) => void
    onNavigate?: (payload: Record<string, unknown>) => void
    onCommand?: (payload: Record<string, unknown>) => void
  }) => PctSyncHandle
}

export const PCT_APP_ID = 'laiyipao-h5'
export const PCT_SCENE: PctScene = 'game'
export const RETURN_SHELL_ID = 'pct-return-shell'

const Pct = (globalThis as { PctTheme?: PctThemeApi }).PctTheme

function readStored(storage: Storage | null): Partial<PctThemeState> {
  if (!storage) return {}
  try {
    const raw = storage.getItem('pct-theme')
    if (!raw) return {}
    const parsed: unknown = JSON.parse(raw)
    if (!parsed || typeof parsed !== 'object') return {}
    const v = parsed as Record<string, unknown>
    return {
      theme: v.theme === 'dark' || v.theme === 'light' ? v.theme : undefined,
      paused: typeof v.paused === 'boolean' ? v.paused : undefined,
    }
  } catch {
    return {}
  }
}

export interface InstallPctH5Options {
  win?: Window
  doc?: Document
  storage?: Storage | null
  embedded?: boolean
}

export interface InstalledPctH5Theme {
  state: PctThemeState
  embedded: boolean
  sync: PctSyncHandle | null
  topbar: { dispose: () => void } | null
  destroy: () => void
}

export function installPctH5Theme(options: InstallPctH5Options = {}): InstalledPctH5Theme {
  if (!Pct) throw new Error('PctTheme 未加载：请先 import 共享包 theme-init.js')
  const win = options.win ?? window
  const doc = options.doc ?? win.document
  const root = doc.documentElement
  const embedded = options.embedded ?? isSameOriginEmbedded(win)
  const stored = readStored(
    options.storage === undefined
      ? (() => {
          try {
            return win.localStorage
          } catch {
            return null
          }
        })()
      : options.storage,
  )
  const autoPaused = Pct.prefersReducedMotion() || Pct.prefersReducedTransparency()

  const state = Pct.applyTheme(root, {
    theme: stored.theme ?? 'dark',
    scene: PCT_SCENE,
    paused: stored.paused ?? autoPaused,
  })
  // s1 §3.2：首帧同步标记同源嵌入态，隐藏主壳已提供的返回入口与重复顶栏。
  root.setAttribute('data-pct-embedded', embedded ? 'true' : 'false')

  let sync: PctSyncHandle | null = null
  if (embedded) {
    sync = Pct.createThemeSync({
      root,
      target: win.parent,
      appId: PCT_APP_ID,
      expectedOrigin: win.location.origin,
      expectedSource: win.parent,
      applyTheme: true,
      onTheme: (_payload, type) => {
        if (type === 'pct:theme-sync') {
          sync?.sendThemeState({
            ...Pct.readTheme(root),
            scene: PCT_SCENE,
            appId: PCT_APP_ID,
          })
        }
      },
    })
    sync.sendReady({ appId: PCT_APP_ID, version: 1 })
    sync.sendThemeState({ ...state, appId: PCT_APP_ID })
  }

  // 「返回主壳」入口：同源跳转 `/`，不调用 uni.navigateBack，不改页面栈
  const onClick = () => {
    try {
      if (embedded && win.top && win.top !== win) {
        win.top.location.assign('/')
        return
      }
    } catch {
      // 跨域顶层不可达时退回当前窗口跳转
    }
    win.location.assign('/')
  }
  let button: HTMLButtonElement | null = null
  const mountReturnShell = () => {
    // 嵌入态由 pct-h5-layout.css 的 :root[data-pct-embedded="true"] 隐藏；
    // 仍挂载按钮以保留既有返回顶层跳转守卫与 DOM 语义。
    if (!doc.body || doc.getElementById(RETURN_SHELL_ID)) return
    button = doc.createElement('button')
    button.id = RETURN_SHELL_ID
    button.type = 'button'
    button.className = 'pct-return-shell'
    button.setAttribute('aria-label', '返回主壳')
    button.textContent = '返回主壳'
    button.addEventListener('click', onClick)
    doc.body.appendChild(button)
  }
  if (doc.body) mountReturnShell()
  else doc.addEventListener('DOMContentLoaded', mountReturnShell, { once: true })

  // H5 统一顶栏（t5）：品牌名 + 主题切换 + 返回主壳/返回按钮，隐藏 uni-page-head 占位
  let topbar: { dispose: () => void } | null = null
  try {
    topbar = mountPctH5Topbar({
      appId: PCT_APP_ID,
      title: '',
      scene: PCT_SCENE,
      back: true,
      noCss: true,
      noThemeInit: true,
    }) as { dispose: () => void }
  } catch {
    topbar = null
  }

  return {
    state,
    embedded,
    sync,
    topbar,
    destroy: () => {
      doc.removeEventListener('DOMContentLoaded', mountReturnShell)
      button?.removeEventListener('click', onClick)
      button?.remove()
      sync?.destroy()
      topbar?.dispose()
      root.removeAttribute('data-pct-embedded')
    },
  }
}

/** 同源 iframe 判定：跨域父级读取 location.origin 会抛错，此时按独立态处理。 */
function isSameOriginEmbedded(win: Window): boolean {
  try {
    return win.parent !== win && win.parent.location.origin === win.location.origin
  } catch {
    return false
  }
}

export const pctH5Theme =
  typeof window !== 'undefined' && typeof document !== 'undefined' ? installPctH5Theme() : null
