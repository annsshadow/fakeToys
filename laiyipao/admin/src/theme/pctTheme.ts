// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * laiyipao admin 统一 GLASS 薄适配器（pct-shell v1）。
 *
 * 职责仅限：
 * 1. 首帧同步读取同源 localStorage["pct-theme"]，在 <html> 写 data-pct-theme /
 *    data-pct-paused / data-pct-scene="game"（不写 data-pct-tier/material/motion）；
 * 2. 嵌入主壳时校验 origin/source/protocol/version/id 后做双向主题同步与路由下推；
 * 3. 嵌入态把 Ctrl/⌘+K 转发给主壳统一命令面板，独立运行态保留 AdminLayout 原行为。
 *
 * 既有 html.dark、--lyp-*、--el-*、CSP、按需加载与命令面板全部不动。
 */
// @ts-ignore -- 共享包为零依赖 ES2020 JS，无 TS 声明；仅取 globalThis.PctTheme
import '../../../../packages/shared-pc-theme/theme-init.js'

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

export const PCT_APP_ID = 'laiyipao-admin'
export const PCT_SCENE: PctScene = 'game'

const Pct = (globalThis as { PctTheme?: PctThemeApi }).PctTheme

let routerPushHandler: ((path: string) => void) | null = null
const pendingPaths: string[] = []

/** 在 main.ts 创建 router 后绑定，避免在首屏模块里动态 import router。 */
export function bindPctRouterPush(fn: (path: string) => void): void {
  routerPushHandler = fn
  for (const path of pendingPaths.splice(0)) fn(path)
}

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

export interface InstallPctThemeOptions {
  /** 默认 document.documentElement；测试可注入独立根元素。 */
  root?: Element
  /** 默认 window；测试可注入独立窗口。 */
  target?: Window
  /** 默认 localStorage；同源存储不可用时传 null。 */
  storage?: Storage | null
  /** 默认 window.parent !== window。 */
  embedded?: boolean
  /** 默认懒加载既有 router 并 push；测试可注入 spy。 */
  routerPush?: (path: string) => void
}

export interface InstalledPctTheme {
  state: PctThemeState
  embedded: boolean
  sync: PctSyncHandle | null
  destroy: () => void
}

/**
 * 同步安装主题与协议；在 main.ts 最早处调用以避免首帧闪烁。
 * 独立运行态不注册 postMessage 监听，也不改写既有键盘行为。
 */
export function installPctTheme(options: InstallPctThemeOptions = {}): InstalledPctTheme {
  if (!Pct) throw new Error('PctTheme 未加载：请先 import 共享包 theme-init.js')
  const win = options.target ?? window
  const root = options.root ?? win.document.documentElement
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
  // s1 §2.1：首帧同步标记同源嵌入态，供 :root[data-pct-embedded="true"] 隐藏重复 chrome。
  root.setAttribute('data-pct-embedded', embedded ? 'true' : 'false')

  let sync: PctSyncHandle | null = null
  const onKeydown = (e: KeyboardEvent) => {
    if (!embedded || e.defaultPrevented) return
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault()
      e.stopPropagation()
      sync?.send('pct:command', { action: 'open-command' })
    }
  }

  if (embedded) {
    sync = Pct.createThemeSync({
      root,
      target: win.parent,
      appId: PCT_APP_ID,
      expectedOrigin: win.location.origin,
      expectedSource: win.parent,
      applyTheme: true,
      onTheme: (_payload, type) => {
        // 仅在主壳下推主题时回执，避免主题态消息互相回显
        if (type === 'pct:theme-sync') {
          sync?.sendThemeState({
            ...Pct.readTheme(root),
            scene: PCT_SCENE,
            appId: PCT_APP_ID,
          })
        }
      },
      onNavigate: (payload) => {
        const path = payload.path
        if (typeof path !== 'string' || !path.startsWith('/')) return
        if (options.routerPush) {
          options.routerPush(path)
        } else if (routerPushHandler) {
          routerPushHandler(path)
        } else {
          pendingPaths.push(path)
        }
      },
    })
    win.addEventListener('keydown', onKeydown, true)
    sync.sendReady({ appId: PCT_APP_ID, version: 1 })
    sync.sendThemeState({ ...state, appId: PCT_APP_ID })
  }

  return {
    state,
    embedded,
    sync,
    destroy: () => {
      win.removeEventListener('keydown', onKeydown, true)
      sync?.destroy()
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

// 独立运行与嵌入运行均在模块加载时同步执行（无动态 import 闪烁）。
export const pctTheme = typeof window !== 'undefined' ? installPctTheme() : null
