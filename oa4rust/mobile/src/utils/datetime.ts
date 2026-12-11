// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 解析服务端返回的时间（R152）。
 *
 * iOS WebView（Safari）里 `new Date('2026-11-07 10:30:00')` 是 Invalid Date，
 * Android/桌面 Chromium 却能手解析，于是同一份数据在 iPhone 上会退化成原始字符串。
 * 这里对「无时区」的 `YYYY-MM-DD[ T]HH:mm[:ss]` 显式按本地时间构造 Date，
 * 带 `Z`/`±hh:mm` 时区标记或其它可被标准解析的写法仍交给 `new Date`。
 */
const LOCAL_PATTERN = /^(\d{4})[-/](\d{1,2})[-/](\d{1,2})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2}))?)?$/

export function parseServerDate(value: unknown): Date | null {
  if (value instanceof Date) return Number.isNaN(value.valueOf()) ? null : value
  if (typeof value === 'number') {
    // 有限数的毫秒时间戳总能构成合法 Date；NaN/Infinity 已在上面挡掉。
    return Number.isFinite(value) ? new Date(value) : null
  }
  if (typeof value !== 'string') return null
  const text = value.trim()
  if (!text) return null
  const local = LOCAL_PATTERN.exec(text)
  if (local) {
    const [, y, mo, d, h = '0', mi = '0', s = '0'] = local
    const hh = Number(h)
    const mm = Number(mi)
    const ss = Number(s)
    // 时/分/秒越界时 Date 构造会静默进位（10:61 -> 11:01、10:30:60 -> 10:31:00），
    // 必须显式拒绝（对齐桌面 R175），否则脏时间被当合法时刻展示或参与排序。
    if (hh > 23 || mm > 59 || ss > 59) return null
    const date = new Date(Number(y), Number(mo) - 1, Number(d), hh, mm, ss)
    // 2 月 30 日这类「格式对但日子不存在」的输入会被 rollover，回读校验后拒绝。
    if (date.getFullYear() !== Number(y) || date.getMonth() !== Number(mo) - 1 || date.getDate() !== Number(d)) {
      return null
    }
    return date
  }
  const parsed = new Date(text)
  return Number.isNaN(parsed.valueOf()) ? null : parsed
}

/**
 * 把服务端时间格式化为本地 `YYYY-MM-DD HH:mm`（分钟精度，去微秒/秒）。
 *
 * 后端会回 `2026-11-22 03:39:09.735046` 这类带小数的秒，直出对用户无意义（R522）。
 * 先剥掉秒的小数部分再交给 parseServerDate：iOS WebView 不认带微秒的写法，
 * 直接 new Date 会 Invalid Date（见 R152）。
 * 解析失败（含空值）时回落原串；空值回落空串，绝不显示 Invalid Date。
 */
export function formatDateTime(value?: string): string {
  if (!value) return ''
  const text = String(value).trim()
  if (!text) return ''
  const date = parseServerDate(text.replace(/(\d{2}:\d{2}:\d{2})\.\d+/, '$1'))
  if (!date) return String(value)
  const pad = (n: number): string => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`
}
