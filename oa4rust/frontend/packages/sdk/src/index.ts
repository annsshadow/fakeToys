// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 根入口：只导出框架无关的 `./core`（C10 批次2）。
 *
 * Vue 绑定（app/session/router/theme/i18n/vue/widget）已隔离到
 * `@oa4rust/sdk/vue`：主入口的传递 import 链不得出现
 * vue / pinia / vue-router / vue-i18n（守卫 test 见 frameworkAgnostic.contract.test.ts）。
 *
 * 新代码按运行时选择入口：非 Vue 运行时用 `@oa4rust/sdk/core`，
 * Vue 应用用 `@oa4rust/sdk/vue`。
 */

export * from './core'
