// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 移动端枚举中文化的单一来源。
 *
 * 后端在流程任务、文档、考勤、CMS 栏目等对象上返回英文枚举，uni-app 模板直出会露出
 * active / rejected 这类原值。页面一律经 statusLabel 渲染：
 * - 大小写不敏感，忽略首尾空白；
 * - 未知枚举原样返回（不伪造中文，后端新增值仍可排查）；
 * - 空值返回空串，由调用方决定是否显示「—」。
 */
const STATUS_LABELS: Record<string, string> = {
  draft: '草稿',
  pending: '待处理',
  processing: '处理中',
  running: '运行中',
  active: '生效中',
  inactive: '已停用',
  published: '已发布',
  completed: '已完成',
  complete: '已完成',
  done: '已完成',
  canceled: '已取消',
  cancelled: '已取消',
  rejected: '已退回',
  error: '异常',
  deleted: '已删除',
  suspended: '已挂起',
  disabled: '已停用',
  enabled: '已启用',
  // 考勤明细/打卡结果的既有英文口径（attendance.vue 的汇总逻辑同样按 normal/abnormal 识别）。
  normal: '正常',
  abnormal: '异常',
}

export function statusLabel(value: unknown): string {
  if (value === null || value === undefined) return ''
  const raw = typeof value === 'string' ? value : String(value)
  const key = raw.trim().toLowerCase()
  if (!key) return ''
  return STATUS_LABELS[key] ?? raw
}
