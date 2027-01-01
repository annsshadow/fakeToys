// SPDX-License-Identifier: AGPL-3.0-or-later
// 共享 GLASS 主题包（packages/shared-pc-theme）的零依赖 JS 桥接类型声明。
declare module '@shared-pc/theme' {
  export type PctThemeMode = 'dark' | 'light'
  export type PctScene = 'oa' | 'game' | 'ai'

  export interface PctThemeState {
    theme: PctThemeMode | null
    scene: PctScene | null
    paused: boolean
  }

  export interface PctThemeSyncOptions {
    root?: HTMLElement
    expectedOrigin?: string
    expectedSource?: MessageEventSource | null
    target?: Window
    appId?: string
    applyTheme?: boolean
    onTheme?: (payload: Record<string, unknown>, type: 'pct:theme-sync' | 'pct:theme-state') => void
    onReady?: (payload: Record<string, unknown>) => void
    onNavigate?: (payload: Record<string, unknown>) => void
    onCommand?: (payload: Record<string, unknown>) => void
  }

  export interface PctThemeSync {
    send(type: string, payload?: Record<string, unknown>): Record<string, unknown> | null
    sendReady(payload?: Record<string, unknown>): Record<string, unknown> | null
    sendThemeState(payload?: Record<string, unknown>): Record<string, unknown> | null
    sendThemeSync(payload?: Record<string, unknown>): Record<string, unknown> | null
    destroy(): void
  }

  const PctTheme: {
    PROTOCOL: 'pct-shell'
    VERSION: 1
    STORAGE_KEY: string
    THEMES: readonly PctThemeMode[]
    SCENES: readonly PctScene[]
    applyTheme(
      root?: Element | null,
      options?: Partial<{ theme: PctThemeMode; scene: PctScene; paused: boolean }>,
    ): PctThemeState
    readTheme(root?: Element | null): PctThemeState
    createThemeSync(options?: PctThemeSyncOptions): PctThemeSync
    prefersReducedMotion(): boolean
    prefersReducedTransparency(): boolean
    supportsBackdropFilter(): boolean
  }
  export default PctTheme
}

declare module '@shared-pc/theme/fx/loader.js' {
  export function loadPctFx(options?: { eager?: boolean }): void
  export function disposePctFx(): void
}
