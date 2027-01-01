// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { createApp } from 'vue'
import { createPinia } from 'pinia'

import App from './App.vue'
import { router } from './router'
import { installSkipLink } from './utils/skipLink'

// ⚠️ 必须先于 main.css 引入：Element Plus 的深色变量定义在
// `html.dark` 下，而 main.css 要在它之后把品牌色板映射回 `--el-*`。
// 顺序颠倒时，dark 包的默认灰会盖掉品牌色。
//
// 为什么需要它：后台页面一直是深色（`--lyp-bg: #0d1117`），但 Element Plus
// 默认是浅色主题 —— 卡片/表格/输入框全是纯白，和深色底拼在一起割裂感很强。
import 'element-plus/theme-chalk/dark/css-vars.css'
// 统一 GLASS 公共层（加载顺序见 docs/design/unified-component-skin-spec.md §4）
import '../../../packages/shared-pc-theme/tokens/tokens.css'
import '../../../packages/shared-pc-theme/effects/pc-glass.css'
import '../../../packages/shared-pc-theme/effects/effects.css'
import '../../../packages/shared-pc-theme/components/pct.css'
import './styles/main.css'
import '../../../packages/shared-pc-theme/adapters/laiyipao/theme.css'
import './styles/pct-light.css'
import './styles/pct-layout.css'
// 最早处同步应用根属性（读同源 localStorage["pct-theme"]），避免首帧闪烁
import { bindPctRouterPush } from './theme/pctTheme'
import { loadPctFx } from '../../../packages/shared-pc-theme/fx/loader.js'

// 满档招牌特效异步层：仅空闲追加 <link data-pct-fx>，不新增档位/降级 UI
loadPctFx()

// ⚠️ 这里**不再** `app.use(ElementPlus)`。
//
// 原因：整包注册会把 element-plus 全量打进产物（实测 901 KB，占 45%）。
// 改为按需引入后，模板里用到的 `el-*` 由 `unplugin-vue-components`
// 在编译期自动 import（见 `vite.config.ts`）。
//
// **语言包**随之改由 `App.vue` 的 `<el-config-provider :locale>` 提供 ——
// 它是按需模式下唯一正确的注入方式。
//
// ⚠️ 移除整包注册有个**静默失败**风险：语言包如果没接上，
// 页面不会报错，只会把分页/日期选择器的文案从中文变成英文。
// `tests/DashboardView.test.ts` 那类断言中文文案的测试会先红，
// 但它们未必覆盖到 `el-pagination` 的内部文案 —— 所以这里写明。
const app = createApp(App)
app.use(createPinia())
app.use(router)
bindPctRouterPush((path) => void router.push(path))
// WCAG 2.4.1：跳转链接装在 #app 之外，路由切换不会移除；须早于 mount。
installSkipLink()
app.mount('#app')
