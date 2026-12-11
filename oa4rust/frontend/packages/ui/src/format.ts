/* Copyright (C) 2026 annsshadow */
/* SPDX-License-Identifier: AGPL-3.0-or-later */

/** 统一清洗流程任务标题：剥离后端 start: 前缀，供各 PC 视图复用。 */
export function formatTaskTitle(raw: unknown): string {
  const value = String(raw ?? '').trim()
  return value.replace(/^start:\s*/i, '')
}
