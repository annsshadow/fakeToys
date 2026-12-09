// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 空值兜底统一口径（R505 / t64）。
 * 后端字段缺失时 `?? '—'` 只能拦 null/undefined：空串（例如 unit_id 是脏值、
 * LEFT JOIN x_org_unit 不到，后端按合同返回 unitName:""）会原样渲染成整格空白，
 * 用户看到的是「渲染坏了」而不是「没有数据」。本工具是这类展示的唯一来源：
 * - null / undefined / 空串 / 全空白 → '—'；
 * - 数字与布尔按 String(value) 保留（0 与 false 不能被当空值吞掉）；
 * - 其余取 String(value).trim()。
 * 纯函数、无副作用、无 Vue 依赖，便于单测。
 */
export function textOrDash(value: unknown): string {
  if (value === null || value === undefined) return '—'
  const text = String(value).trim()
  return text === '' ? '—' : text
}
