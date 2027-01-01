// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import React from 'react'
import ReactDOM from 'react-dom/client'
import App from './App'
import { installGlobalErrorGuard } from './globalErrorGuard'
import PctThemeProvider from './theme/PctThemeProvider'
import './index.css'
import '../../../packages/shared-pc-theme/tokens/tokens.css'
import '../../../packages/shared-pc-theme/effects/pc-glass.css'
import '../../../packages/shared-pc-theme/effects/effects.css'
import '../../../packages/shared-pc-theme/components/pct.css'
import './theme/pct.css'
import { loadPctFx } from '../../../packages/shared-pc-theme/fx/loader.js'

// t626：异步期全局兜底（unhandledrejection / error），与 ErrorBoundary 的渲染期兜底互补。
// 必须在任何业务代码之前注册，才能接住模块初始化阶段的失败；UI 提示统一走 antd message。
installGlobalErrorGuard()

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <PctThemeProvider>
      <App />
    </PctThemeProvider>
  </React.StrictMode>,
)

// 满档 GLASS 特效与 .ant-* 构件皮肤在空闲时注入（尊重 reduced-motion / data-pct-paused）
void loadPctFx()
