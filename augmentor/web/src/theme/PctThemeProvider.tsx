// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { useEffect, useMemo, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { ConfigProvider, theme } from 'antd'
import zhCN from 'antd/locale/zh_CN'
import {
  PCT_SCENE,
  antdThemeConfig,
  isPctEmbedded,
  readInitialMode,
  type PctMode,
} from './pctTheme'
import { PctModeContext } from './pctThemeContext'

/** 首帧渲染前同步写入双态标记，嵌入态隐藏主壳重复导航/页头而不闪烁。 */
function applyEmbeddedFlag(): void {
  if (typeof document === 'undefined') return
  document.documentElement.setAttribute('data-pct-embedded', isPctEmbedded() ? 'true' : 'false')
}

/** ConfigProvider token 与 pct-shell v1 同步的唯一挂载点。 */
/** 先同步 data-pct-theme，再读取共享 CSS 令牌构造 AntD 6 ThemeConfig。 */
function applyMode(mode: PctMode): PctMode {
  if (typeof document !== 'undefined') {
    const root = document.documentElement
    applyEmbeddedFlag()
    // 先清掉上一轮 AntD 反向写入的内联 --pct-*，否则会遮住新模式的共享 CSS 令牌，
    // 导致 antdThemeConfig 读到旧色值并把暗色锁死在行内样式中。
    for (const name of Array.from(root.style)) {
      if (name.startsWith('--pct-')) root.style.removeProperty(name)
    }
    if (window.PctTheme) {
      window.PctTheme.applyTheme(root, { theme: mode, scene: PCT_SCENE })
    } else {
      root.setAttribute('data-pct-theme', mode)
      root.setAttribute('data-pct-scene', PCT_SCENE)
    }
  }
  return mode
}

export default function PctThemeProvider({ children }: { children: ReactNode }) {
  const [mode, setMode] = useState<PctMode>(() => applyMode(readInitialMode()))
  const config = useMemo(() => antdThemeConfig(mode), [mode])
  const resolvedToken = useMemo(() => theme.getDesignToken(config), [config])
  const modeRef = useRef(mode)
  modeRef.current = mode

  useEffect(() => {
    let active = true
    let destroy: (() => void) | undefined
    // 共享 theme-init.js 与适配器走异步 chunk，避免撑大入口 JS（50 kB 预算）
    void Promise.all([
      // @ts-expect-error 共享 theme-init.js 为零依赖 IIFE，无 TS 类型声明
      import('../../../../packages/shared-pc-theme/theme-init.js'),
      import('../../../../packages/shared-pc-theme/adapters/augmentor/theme.ts'),
    ]).then(() => {
      const api = window.PctTheme
      if (!active || !api) return
      applyMode(modeRef.current)
      const embedded = isPctEmbedded()
      const sync = api.createThemeSync({
        root: document.documentElement,
        target: embedded ? window.parent : null,
        expectedOrigin: window.location.origin,
        expectedSource: embedded ? window.parent : null,
        appId: 'augmentor',
        onTheme: (payload) => {
          if (payload.theme === 'dark' || payload.theme === 'light')
            setMode(applyMode(payload.theme))
        },
      })
      destroy = sync.destroy
      sync.sendReady({ appId: 'augmentor', version: 1 })
      sync.sendThemeState({ ...api.readTheme(document.documentElement), appId: 'augmentor' })
    })
    return () => {
      active = false
      destroy?.()
    }
  }, [])

  useEffect(() => {
    let active = true
    void import('../../../../packages/shared-pc-theme/adapters/augmentor/theme.ts').then(
      (adapter) => {
        if (active) {
          adapter.applyAugmentorPctTokens(
            resolvedToken as unknown as Parameters<typeof adapter.applyAugmentorPctTokens>[0],
            document.documentElement,
          )
        }
      },
    )
    return () => {
      active = false
    }
  }, [mode, resolvedToken])

  return (
    <PctModeContext.Provider value={mode}>
      <ConfigProvider locale={zhCN} theme={config}>
        {children}
      </ConfigProvider>
    </PctModeContext.Provider>
  )
}
