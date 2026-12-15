// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Directive } from 'vue'

// R61 修复：uni-app H5 原生 input.uni-input-input 的属性白名单丢弃 aria-label，
// 全局指令在 mounted/updated 把可访问名桥接到原生 input（只改名，不碰值/事件/class）。
//
// 单独成模块是为了让测试也注册同一份实现（src/test/setup.ts）：
// 测试里若不注册指令，Vue 只会警告「Failed to resolve directive」，
// 组件断言的是外层节点而不是真实桥接后的原生 input。
export function applyAriaNative(el: HTMLElement, label: string) {
  const name = label || el.getAttribute('aria-label')
  const native: Element | null =
    el.tagName === 'INPUT' && el.classList.contains('uni-input-input')
      ? el
      : el.querySelector('input.uni-input-input')
  if (native) {
    if (name) native.setAttribute('aria-label', name)
    const invalid = el.getAttribute('aria-invalid')
    if (invalid !== null) native.setAttribute('aria-invalid', invalid)
    else native.removeAttribute('aria-invalid')
    const desc = el.getAttribute('aria-describedby')
    if (desc !== null) native.setAttribute('aria-describedby', desc)
    else native.removeAttribute('aria-describedby')
  }
}

export const ariaNative: Directive<HTMLElement, string> = {
  mounted(el, binding) { applyAriaNative(el, binding.value) },
  updated(el, binding) { applyAriaNative(el, binding.value) },
}
