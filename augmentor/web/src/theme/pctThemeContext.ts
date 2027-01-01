// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { createContext, useContext } from 'react'
import type { PctMode } from './pctTheme'

export const PctModeContext = createContext<PctMode>('dark')

/** 读取当前 pct 主题模式，供 ECharts 等需要重算的结论使用。 */
export function usePctMode(): PctMode {
  return useContext(PctModeContext)
}
