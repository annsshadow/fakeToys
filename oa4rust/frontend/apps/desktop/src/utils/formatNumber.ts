// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 人类可读的百分比（R164）。桌面端 FormDesigner / ProcessDesigner /
 * QueryStatementDesigner 三页原先各写一份：错误率用 (x*100).toFixed(2)%、成功率用
 * .toFixed(1)% 或 Math.round()%、方向分布用 .toFixed(1)%，精度与空值处理均不一致；
 * 空执行历史甚至固定返回 '100%'，把「无数据」误报成「全部成功」；count/0 产生
 * NaN% 时会把 'NaN%' 直接渲染给用户。本工具统一为下列契约：
 * - 入参为 0..1 的比例值（数字或数值字符串），digits 默认 1 位小数；
 * - 输出固定精度并带 % 字符串，digits=0 时输出整数百分比；
 * - 无效值（缺失、空串、非数字、NaN/Infinity、负数）与 0/0 的 NaN 一律返回 '—'。
 */
export function formatPercent(value: unknown, digits = 1): string {
  const n = typeof value === 'string' && value.trim() ? Number(value) : value
  if (typeof n !== 'number' || !Number.isFinite(n) || n < 0) return '—'
  return `${(n * 100).toFixed(digits)}%`
}

/**
 * 千分位数字（不依赖浏览器 locale）。
 *
 * 手写分组而不用 Intl.NumberFormat：不同运行时/ICU 版本的分组分隔符与数字形态
 * 可能不同，测试必须稳定。契约：
 * - 接受数字或数值字符串，digits 为小数位（默认 0，四舍五入）；
 * - 负数保留符号，-0.4 在 digits=0 时输出 '0'（不输出 '-0'）；
 * - 无效值（缺失、空串、非数字、NaN/Infinity）返回 '—'。
 */
export function formatNumber(value: unknown, digits = 0): string {
  const n = typeof value === 'string' && value.trim() ? Number(value) : value
  if (typeof n !== 'number' || !Number.isFinite(n)) return '—'
  const d = Number.isFinite(digits) ? Math.max(0, Math.trunc(digits)) : 0
  const [int, frac] = Math.abs(n).toFixed(d).split('.')
  const grouped = int.replace(/\B(?=(\d{3})+(?!\d))/g, ',')
  const rounded = Number(`${grouped.replace(/,/g, '')}${frac ? `.${frac}` : ''}`)
  const sign = n < 0 && rounded !== 0 ? '-' : ''
  return `${sign}${grouped}${frac ? `.${frac}` : ''}`
}

/**
 * 金额（人民币元）：两位小数 + 千分位 + ¥ 前缀，负数写成 -¥。
 *
 * 只做展示舍入，不做任何金额运算：金额的加减/比较必须在后端用定点数完成，
 * 前端不得把浮点数相加后当作金额（这是审计结论，也是本函数的边界）。
 */
export function formatMoney(value: unknown): string {
  const text = formatNumber(value, 2)
  if (text === '—') return '—'
  return text.startsWith('-') ? `-¥${text.slice(1)}` : `¥${text}`
}
