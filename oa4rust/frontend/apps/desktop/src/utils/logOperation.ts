// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t127 日志操作详情中文化：x_cms_log.operation_detail 存的是英文短句，
 * 只在展示层映射，不改库、不影响 CSV 导出（导出仍用原始字段值）。
 */
export const LOG_OPERATION_LABELS: Readonly<Record<string, string>> = {
  'document created': '创建文档',
  'document updated': '更新文档',
  'document deleted': '删除文档',
  'document published': '发布文档',
  'document canceled': '撤回文档',
  'document revoked': '撤回文档',
  'document reviewed': '审核文档',
}

/** 映射操作原文；未收录时原样返回（视图对小号灰字标注），空值给「—」。 */
export function logOperationText(detail?: string | null): string {
  const raw = String(detail ?? '').trim()
  if (!raw) return '—'
  return LOG_OPERATION_LABELS[raw] ?? raw
}

/** 是否已收录中文映射（视图据此决定是否加「原文」灰字样式）。 */
export function isLogOperationMapped(detail?: string | null): boolean {
  const raw = String(detail ?? '').trim()
  return Boolean(raw) && Object.prototype.hasOwnProperty.call(LOG_OPERATION_LABELS, raw)
}

/**
 * 日志「操作」列中文化：x_cms_log.operation_type 存的是机器值
 * （create / update / delete / publish / publish_cancel / review），
 * 同样只在展示层映射，不改库、不影响 CSV 导出（导出仍用原始字段值）。
 */
export const LOG_OPERATION_TYPE_LABELS: Readonly<Record<string, string>> = {
  create: '创建',
  update: '更新',
  delete: '删除',
  publish: '发布',
  publish_cancel: '撤回',
  review: '审核',
}

/** 映射操作类型机器值（大小写不敏感）；未登记取值原样返回，空值给「—」。 */
export function logOperationTypeText(operationType?: string | null): string {
  const raw = String(operationType ?? '').trim()
  if (!raw) return '—'
  return LOG_OPERATION_TYPE_LABELS[raw.toLowerCase()] ?? raw
}
