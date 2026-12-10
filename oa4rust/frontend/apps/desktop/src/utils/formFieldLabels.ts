// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批表单字段键 → 中文标签（展示层唯一来源）。
 *
 * 只做翻译，不做猜测：未登记的键原样返回 key，既不吞掉真实键名，也不编造中文。
 * 键名大小写不敏感（后端/表单设计器可能给 Reason 或 reason），找不到就原样。
 */
export const FORM_FIELD_LABELS: Record<string, string> = {
  reason: '事由',
  days: '天数',
  comment: '备注',
  amount: '金额',
  title: '标题',
  remark: '说明',
  startDate: '开始日期',
  endDate: '结束日期',
}

const NORMALIZED_LABELS: Record<string, string> = Object.fromEntries(
  Object.entries(FORM_FIELD_LABELS).map(([key, label]) => [key.toLowerCase(), label]),
)

/** 已知键给中文标签，未登记键原样返回；空键返回空串。 */
export function formFieldLabel(key: string): string {
  const raw = String(key ?? '').trim()
  if (!raw) return raw
  return FORM_FIELD_LABELS[raw] ?? NORMALIZED_LABELS[raw.toLowerCase()] ?? raw
}
