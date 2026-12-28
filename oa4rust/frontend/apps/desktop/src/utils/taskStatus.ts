// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 审批任务状态展示口径：后端 x_task.task_status 是英文枚举，界面只显示中文。
 * - 已知枚举统一映射；未登记枚举保留原文（可辨识），不显示空白；
 * - 只有 active / processing 的任务可办理（与后端办理校验同口径），其余给中文原因。
 */

export const TASK_STATUS_LABELS: Record<string, string> = {
  active: '进行中',
  pending: '待处理',
  processing: '处理中',
  completed: '已完成',
  rejected: '已驳回',
  returned: '已退回',
  retracted: '已撤回',
  terminated: '已终止',
  rerouted: '已改派',
  expired: '已过期',
  urged: '已催办',
  cancelled: '已取消',
  canceled: '已取消',
  paused: '已暂停',
  replaced: '已转办',
  pressed: '已压单',
}

export const TASK_STATUS_TONES: Record<string, string> = {
  active: 'warn',
  pending: 'warn',
  processing: 'warn',
  completed: 'success',
  rejected: 'danger',
  expired: 'danger',
  urged: 'warn',
}

export function normalizeTaskStatus(raw: unknown): string {
  return String(raw ?? '').trim().toLowerCase()
}

/** 中文状态文案：已知枚举中文化，未登记枚举保留原文，空值给「—」。 */
export function taskStatusText(raw: unknown): string {
  const text = String(raw ?? '').trim()
  if (!text) return '—'
  return TASK_STATUS_LABELS[text.toLowerCase()] ?? text
}

/** 是否处于可办理状态：仅进行中/处理中可提交（后端对其它状态返回 400）。 */
export function isTaskStatusActionable(raw: unknown): boolean {
  const key = normalizeTaskStatus(raw)
  return key === 'active' || key === 'processing'
}

/** 不可办理时的中文原因；可办理返回空串。 */
export function taskStatusBlockReason(raw: unknown): string {
  const key = normalizeTaskStatus(raw)
  if (!key) return '未获取到任务状态，暂不可办理审批。'
  if (key === 'active' || key === 'processing') return ''
  return `当前任务状态为「${taskStatusText(raw)}」，不可办理审批；仅「进行中/处理中」的任务可提交。`
}
