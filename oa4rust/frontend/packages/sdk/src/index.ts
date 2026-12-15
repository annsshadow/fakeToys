// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 根入口（向后兼容）：等价于 `./core` ∪ `./vue` 的全部导出。
 *
 * 新代码应按运行时选择入口：非 Vue 运行时用 `@oa4rust/sdk/core`，
 * Vue 应用用 `@oa4rust/sdk/vue`。根入口保留是为了不打断既有调用方。
 */

export * from './core'
export * from './vue'
