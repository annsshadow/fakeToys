// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * augmentor/web 统一 GLASS 薄适配器：
 * - 从共享 --pct-* 令牌生成 AntD 6 ConfigProvider theme token（scene=ai）
 * - 把 ConfigProvider 解析后的 token 反向同步到 --pct-* 共享语义层
 * - 按 pct-shell v1 协议与统一主壳同步暗/亮主题（独立运行不受影响）
 */
import { theme } from 'antd'
import type { ThemeConfig } from 'antd'

export type PctMode = 'dark' | 'light'
export const PCT_SCENE = 'ai' as const

interface PctThemeApi {
  PROTOCOL: 'pct-shell'
  VERSION: 1
  STORAGE_KEY: string
  THEMES: string[]
  SCENES: string[]
  applyTheme: (
    root: Element,
    opts: { theme?: string; scene?: string; paused?: boolean },
  ) => {
    theme: string | null
    scene: string | null
    paused: boolean
  }
  readTheme: (root: Element) => { theme: string | null; scene: string | null; paused: boolean }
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
  }) => {
    send: (type: string, payload?: Record<string, unknown>) => unknown
    sendReady: (payload?: Record<string, unknown>) => unknown
    sendThemeState: (payload?: Record<string, unknown>) => unknown
    destroy: () => void
  }
}

declare global {
  interface Window {
    PctTheme?: PctThemeApi
  }
}

/** 共享 tokens.css 已由 main.tsx 按序加载，这里只读不复制令牌表（避免撑大入口 JS）。 */
const readPct = (name: string): string =>
  typeof document === 'undefined'
    ? ''
    : getComputedStyle(document.documentElement).getPropertyValue(name).trim()

const px = (v: string, fallback: number) => Number.parseInt(v, 10) || fallback

/** 由共享令牌构造 AntD 6 ThemeConfig，不引入新色值；调用前须已同步 data-pct-theme。 */
export function antdThemeConfig(mode: PctMode): ThemeConfig {
  const sem = readPct
  const sc = readPct
  const accent = sc('--pct-accent-fill') || 'blue'
  const accentHover = sc('--pct-accent-hover') || accent
  const accentInk = sc('--pct-accent-ink') || accent
  return {
    algorithm: mode === 'dark' ? theme.darkAlgorithm : theme.defaultAlgorithm,
    token: {
      colorPrimary: accent,
      colorPrimaryHover: accentHover,
      colorPrimaryActive: accentHover,
      colorPrimaryText: accentInk,
      colorLink: accentInk,
      colorBgBase: sem('--pct-bg-base') || undefined,
      colorBgLayout: sem('--pct-bg-base') || undefined,
      colorBgContainer: sem('--pct-surface') || undefined,
      colorBgElevated: sem('--pct-bg-elevated') || undefined,
      colorText: sem('--pct-text-primary') || undefined,
      colorTextSecondary: sem('--pct-text-secondary') || undefined,
      colorTextTertiary: sem('--pct-text-tertiary') || undefined,
      colorTextDisabled: sem('--pct-text-disabled') || undefined,
      colorBorder: sem('--pct-border-control') || undefined,
      colorBorderSecondary: sem('--pct-border-hairline') || undefined,
      colorError: sem('--pct-danger') || undefined,
      colorSuccess: sem('--pct-success') || undefined,
      colorWarning: sem('--pct-warning') || undefined,
      colorInfo: sem('--pct-info') || undefined,
      fontFamily: readPct('--pct-font-sans') || undefined,
      fontSize: px(readPct('--pct-fs-base'), 14),
      borderRadius: px(readPct('--pct-radius-md'), 12),
    },
    components: {
      Layout: {
        bodyBg: sem('--pct-bg-base') || undefined,
        headerBg: sem('--pct-surface') || undefined,
        siderBg: sem('--pct-bg-subtle') || undefined,
      },
      Menu: {
        darkItemBg: 'transparent',
        darkSubMenuItemBg: 'transparent',
        darkItemColor: sem('--pct-text-secondary') || undefined,
        darkItemSelectedBg: sem('--pct-accent-soft') || undefined,
        darkItemSelectedColor: accentInk,
      },
    },
  }
}

/** ECharts canvas 不支持 var()，在运行时读取共享令牌的实际色值。 */
export function pctChartColor(tokenName = '--pct-accent-fill'): string {
  return readPct(tokenName) || 'blue'
}

export function readInitialMode(): PctMode {
  if (typeof window === 'undefined') return 'dark'
  try {
    const raw = window.localStorage.getItem('pct-theme')
    const parsed = raw ? (JSON.parse(raw) as { theme?: unknown }) : null
    if (parsed?.theme === 'light' || parsed?.theme === 'dark') return parsed.theme
  } catch {
    // localStorage 不可用时退回 DOM 属性或默认 dark
  }
  const attr = document.documentElement.getAttribute('data-pct-theme')
  return attr === 'light' ? 'light' : 'dark'
}

/** 同源 iframe 嵌入态判定；跨域父窗口不可读时按独立态处理。 */
export function isPctEmbedded(): boolean {
  if (typeof window === 'undefined') return false
  try {
    return Boolean(
      window.parent &&
      window.parent !== window &&
      window.parent.location.origin === window.location.origin,
    )
  } catch {
    return false
  }
}
