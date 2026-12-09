// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 流程展示名清洗（展示层单一来源）。
 * 后端 x_process_definition.name 可能夹带内部键（如 s3-process-<毫秒时间戳>-<随机串>），
 * 这里只做展示清洗、不改后端原值；剥完为空时给中文兜底，保证标题永不为空。
 */
const INTERNAL_PROCESS_KEY = /[a-z0-9][a-z0-9-]*-process-\d+-[a-z0-9]+/gi

export function readableProcessName(value: unknown): string {
  const raw = typeof value === 'string' ? value.trim() : ''
  if (!raw) return '未命名流程'
  const cleaned = raw.replace(INTERNAL_PROCESS_KEY, ' ').replace(/\s+/g, ' ').trim()
  return cleaned || '未命名流程'
}
