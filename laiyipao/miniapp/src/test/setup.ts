// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { config } from '@vue/test-utils'
import { ariaNative } from '../directives/ariaNative'

// 测试与运行时注册同一份 v-aria-native 实现。不注册的话 Vue 只会打
// 「Failed to resolve directive: aria-native」警告，挂载出来的原生 input
// 没有桥接后的可访问名 —— a11y 断言等于在测一个不存在的运行时。
config.global.directives = {
  ...(config.global.directives ?? {}),
  'aria-native': ariaNative,
}
