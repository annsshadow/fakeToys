// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 质量闸评分模式的中文说法（T199）
 *
 * 服务端 `AugmentReportResponse.quality_scoring_mode` 下发的是四个英文枚举值。
 * 直接把 key 上屏，用户看到的是 `partial_ngram` —— 与仓库既有「英文 key 不上屏」
 * 的口径不一致。未知值**原样返回**：服务端以后新增模式时，界面显示新 key 而不是
 * 静默变成空白或「未知」，漏掉一眼就能看出来。
 *
 * 放在 `lib/` 而不是页面文件里：页面文件只应导出组件，否则
 * `react-refresh/only-export-components` 会告警（lint 门禁是零告警）。
 */

/** 已知的评分模式（与 `pipeline.py::_quality_report_fields` 的取值一一对应） */
export const QUALITY_SCORING_MODES = [
  'disabled',
  'model',
  'ngram_approximation',
  'partial_ngram',
] as const

export function qualityModeText(mode: string): string {
  switch (mode) {
    case 'disabled':
      return '未启用'
    case 'model':
      return '模型打分'
    case 'ngram_approximation':
      return 'n-gram 近似（两维都退化）'
    case 'partial_ngram':
      return '部分 n-gram 近似'
    default:
      return mode
  }
}
