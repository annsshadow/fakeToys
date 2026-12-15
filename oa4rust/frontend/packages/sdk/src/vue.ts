// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * Vue 绑定入口（`@oa4rust/sdk/vue`）。
 *
 * 本文件 re-export 的模块依赖 vue / pinia / vue-router / vue-i18n，
 * 只能在 Vue 运行时里使用（桌面端）。移动端应只从 `@oa4rust/sdk/core` 导入。
 */

export { createOAApp } from './app'
export { getLocale, registerMessages, type SupportedLocale, setLocale, useI18n, useI18nInstance } from './i18n'
export { useRouter } from './router'
export { useSession, useSessionStore } from './session'
export { createThemeProvider, type ThemeMode, useTheme } from './theme'
export { defineWidget, getAllWidgets, type WidgetDefinition } from './widget'
