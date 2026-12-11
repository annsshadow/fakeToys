// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 新密码本地预校验，与后端 personal/password.rs 同源规则：
 * 去空白后非空、6-64 位、同时含字母和数字、且不能与原密码相同。
 * 校验失败返回面向用户的错误文案，通过返回 null。
 */
export function validateNewPassword(oldPassword: string, newPassword: string): string | null {
  const trimmedOld = oldPassword.trim()
  const trimmedNew = newPassword.trim()
  if (!trimmedOld || !trimmedNew) return '请填写完整密码'
  const length = Array.from(trimmedNew).length
  if (length < 6 || length > 64) return '新密码长度需为 6-64 位'
  if (!/\p{L}/u.test(trimmedNew) || !/\p{N}/u.test(trimmedNew)) return '新密码需同时包含字母和数字'
  if (trimmedOld === trimmedNew) return '新密码不能与原密码相同'
  return null
}
