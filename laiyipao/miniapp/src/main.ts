// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { createSSRApp } from 'vue'
import App from './App.vue'
import { createPinia } from 'pinia'
import { ariaNative } from './directives/ariaNative'
// #ifdef H5
// 统一 GLASS 公共层（仅 H5 语义/几何/动效子集，不注入 PC 玻璃/FX/UI chunk）
import '../../../packages/shared-pc-theme/tokens/tokens.h5.css'
import '../../../packages/shared-pc-theme/components/pct.css'
import '../../../packages/shared-pc-theme/adapters/h5/theme.css'
import '../../../packages/shared-pc-theme/fx/pct-h5-topbar.css'
import './styles/pct-h5-light.css'
import './styles/pct-h5-components.css'
import './styles/pct-h5-layout.css'
import { installPctH5Theme } from './theme/pctH5'
// @ts-ignore -- 共享包为零依赖 ES2020 JS，无 TS 声明
import { loadPctH5Fx } from '../../../packages/shared-pc-theme/fx/h5.js'
installPctH5Theme()
loadPctH5Fx()
// #endif

export function createApp() {
  const app = createSSRApp(App)
  app.use(createPinia())
  app.directive('aria-native', ariaNative)
  return { app }
}
