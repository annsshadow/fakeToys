// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// t196：/org/accounts 与 /org/directory 不在 /admin 路由下，而后端人员管理类接口对普通账号返回 403。
// 页面保持可打开（普通用户不白屏），但必须把「无权限」与「真的没有数据」区分开，不能假装空列表。
export const ADMIN_ONLY_HINT =
  '需要管理员权限：该页数据仅管理员可见。请联系管理员开通权限，或继续使用其他页面。'

/** 兼容 ApiError.status 与不同后端错误文案：403 / Forbidden / ExceptionAccessDenied。 */
export function isForbiddenError(error: unknown): boolean {
  if (!error) return false
  const status = (error as { status?: number }).status
  if (status === 403) return true
  const text = (error instanceof Error ? error.message : String(error)).toLowerCase()
  return text.includes('forbidden') || text.includes('exceptionaccessdenied') || /\b403\b/.test(text)
}
