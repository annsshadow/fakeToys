// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 纯日期计算助手（无本地时区依赖，便于单测与跨端一致）。
 */

/**
 * 计算给定 "YYYY-MM" 月份的最后一天（返回 "YYYY-MM-DD"）。
 *
 * 全程用 Date.UTC 计算，避免 `new Date(y, m, 0).toISOString()` 这类「按本地时区
 * 构造、再按 UTC 序列化」在 UTC+ 时区下把月末当天 00:00 折成前一天 16:00 UTC、
 * 从而 `slice(0,10)` 少算一天（如 2026-10 的月末被算成 2026-10-30）的问题。
 *
 * @param ym 形如 "2026-10" 的年月（月为 1-12）
 * @returns 该月最后一天的 "YYYY-MM-DD"，如 "2026-10-31"
 */
export function monthEndYMD(ym: string): string {
  const [ys, ms] = ym.split('-')
  const y = Number(ys)
  const m = Number(ms)
  // 该月（1 基）最后一天 = 下一个月索引的 0 号（UTC），getUTCDate 取回天
  const lastDay = new Date(Date.UTC(y, m, 0)).getUTCDate()
  const yy = String(y).padStart(4, '0')
  const mm = String(m).padStart(2, '0')
  return `${yy}-${mm}-${String(lastDay).padStart(2, '0')}`
}

const LOCAL_DATETIME_PATTERN = /^(\d{4})[-/](\d{1,2})[-/](\d{1,2})(?:[ T](\d{1,2}):(\d{2})(?::(\d{2}))?)?$/

/**
 * 解析服务端时间（R154）。
 *
 * iOS WebView（Safari）里 `new Date('2026-11-07 10:30:00')` 是 Invalid Date，
 * Android/桌面 Chromium 却能隐式解析 —— 同一份数据在 iPhone/移动浏览器上会
 * 显示成 `Invalid Date` 或退化为原始字符串。这里对「无时区」的
 * `YYYY-MM-DD[ T]HH:mm[:ss]`（含 `/`）显式按本地时间构造 Date，并回读校验拒绝
 * `2026-02-30` 这类会被 Date 顺延的假日期；带 `Z`/`±hh:mm` 时区标记或其它标准
 * 写法仍交给 `new Date`。数字时间戳与合法 Date 实例直通，非法/空返回 null。
 */
export function parseServerDate(value: unknown): Date | null {
  if (value instanceof Date) return Number.isNaN(value.valueOf()) ? null : value
  if (typeof value === 'number') {
    // 有限数的毫秒时间戳总能构成合法 Date；NaN/Infinity 已在上面挡掉。
    return Number.isFinite(value) ? new Date(value) : null
  }
  if (typeof value !== 'string') return null
  const text = value.trim()
  if (!text) return null
  const local = LOCAL_DATETIME_PATTERN.exec(text)
  if (local) {
    const [, y, mo, d, h = '0', mi = '0', s = '0'] = local
    const hh = Number(h)
    const mm = Number(mi)
    const ss = Number(s)
    // 时/分/秒越界时 Date 构造会静默进位（10:61 -> 11:01、10:30:60 -> 10:31:00），
    // 必须显式拒绝，否则脏数据会被当成合法时刻展示或参与排序。
    if (hh > 23 || mm > 59 || ss > 59) return null
    const date = new Date(Number(y), Number(mo) - 1, Number(d), hh, mm, ss)
    // 2 月 30 日这类「格式对但日子不存在」的输入会被 rollover，回读校验后拒绝。
    if (date.getFullYear() !== Number(y) || date.getMonth() !== Number(mo) - 1 || date.getDate() !== Number(d)) {
      return null
    }
    return date
  }
  // 后端会输出只带小时的历史偏移（如 `+08`）。ISO 解析器要求 `±hh:mm`，对
  // `2026-12-10T09:44:13+08` 直接返回 Invalid Date（空格分隔的老格式反而能容忍）。
  // 只在「时间部分 + 偏移」同时出现时补齐，避免把纯日期 `2026-12-10` 尾部的 `-10` 误当偏移。
  const normalized = text.replace(/(\d{2}:\d{2}(?::\d{2})?(?:\.\d+)?)([+-]\d{2})$/, '$1$2:00')
  const parsed = new Date(normalized)
  return Number.isNaN(parsed.valueOf()) ? null : parsed
}

const DATETIME_LOCALE = 'zh-CN'
const DEFAULT_DATETIME_OPTIONS: Intl.DateTimeFormatOptions = {
  month: '2-digit',
  day: '2-digit',
  hour: '2-digit',
  minute: '2-digit',
}
let defaultDateTimeFormatter: Intl.DateTimeFormat | undefined

/**
 * 格式化服务端时间（R154）：列表页 `fmtTime` 的统一实现。
 * 解析失败时回落原始值，避免 iOS 上把 `Invalid Date` 直接渲染到界面。
 *
 * 未提供 options 是绝对热路径 —— 27 个列表视图每行的 fmtTime 都走这里。
 * `Date.prototype.toLocaleString` 每次调用都会新建 `Intl.DateTimeFormat`，
 * 这里把默认 formatter 缓存为单例，构造成本从「每行一次」摊薄为「全局一次」。
 * 显式带 options 的调用极少（仓库仅 1 处），保留 toLocaleString 原语义不缓存，
 * 避免改变边界选项（如 `{}` 会带时间）的输出契约。
 */
export function formatServerDateTime(value: unknown, options?: Intl.DateTimeFormatOptions): string {
  const date = parseServerDate(value)
  if (!date) return String(value)
  if (options === undefined) {
    defaultDateTimeFormatter ??= new Intl.DateTimeFormat(DATETIME_LOCALE, DEFAULT_DATETIME_OPTIONS)
    return defaultDateTimeFormatter.format(date)
  }
  return date.toLocaleString(DATETIME_LOCALE, options)
}

const pad2 = (n: number): string => String(n).padStart(2, '0')

/**
 * 业务时区：固定 UTC+8（Asia/Shanghai）。
 *
 * 理由：后端是北京时间业务系统（业务日界、签到、定时器都用 UTC+8 口径），
 * 且 Asia/Shanghai 自 1991 年起无夏令时，固定 +8 偏移与 IANA 时区在业务数据
 * 覆盖的日期上等价。全仓唯一的偏移常量在此，views/timerStart.ts 复用。
 */
export const BUSINESS_UTC_OFFSET_HOURS = 8
const BUSINESS_OFFSET_MS = BUSINESS_UTC_OFFSET_HOURS * 60 * 60 * 1000

/**
 * 业务墙钟（UTC+8），返回值的 UTC 字段即北京墙钟，只允许用 getUTC* 读取。
 *
 * - 无时区串（后端返回的北京时间墙钟，含 `/` 分隔）原样取字段，不做时区换算：
 *   浏览器在哪个时区都显示同一个墙钟；
 * - 带 `Z`/`±hh:mm` 的串、数字时间戳与 Date 实例是「瞬时」，先解析再换算到
 *   UTC+8 展示。
 *
 * 这样输出与浏览器时区无关，避免同一数据在上海机器显示 09:44、在 UTC CI 显示
 * 01:44 的不稳定行为。
 */
function businessWallClock(value: unknown): Date | null {
  if (typeof value === 'string' && LOCAL_DATETIME_PATTERN.test(value.trim())) {
    const local = parseServerDate(value)
    if (!local) return null
    // 无时区串已验证为合法墙钟：把字段原样搬到 UTC 字段上，不做本地时区换算。
    return new Date(
      Date.UTC(local.getFullYear(), local.getMonth(), local.getDate(), local.getHours(), local.getMinutes(), local.getSeconds()),
    )
  }
  const instant = parseServerDate(value)
  if (!instant) return null
  return new Date(instant.getTime() + BUSINESS_OFFSET_MS)
}

/**
 * 业务时间（YYYY-MM-DD HH:mm）：列表时间戳的统一展示形态。
 *
 * formatServerDateTime 的默认形态沿用 zh-CN「月/日 时:分」，不含年份，跨年数据
 * 无法区分；列表时间需要完整日期并截到分（秒与微秒不展示）。解析走
 * businessWallClock（失败回落原始值），不新建 Intl.DateTimeFormat 单例，
 * 保持格式化器缓存契约（dateFormatterCache）不变。
 */
export function formatBusinessDateTime(value: unknown): string {
  const wall = businessWallClock(value)
  if (!wall) return String(value)
  return `${wall.getUTCFullYear()}-${pad2(wall.getUTCMonth() + 1)}-${pad2(wall.getUTCDate())} ${pad2(wall.getUTCHours())}:${pad2(wall.getUTCMinutes())}`
}

/**
 * 业务日期（YYYY-MM-DD，UTC+8 墙钟），与 formatBusinessDateTime 同一口径、只到日。
 *
 * 无效/空值返回 fallback（默认空串）：日期筛选直接拿它和 `<input type="date">`
 * 的 YYYY-MM-DD 做字符串比较，无效行返回空串即可被排除；需要展示时传自己的
 * 占位符（如「—」）。
 */
export function formatBusinessDate(value: unknown, fallback = ''): string {
  const wall = businessWallClock(value)
  if (!wall) return fallback
  return `${wall.getUTCFullYear()}-${pad2(wall.getUTCMonth() + 1)}-${pad2(wall.getUTCDate())}`
}

/**
 * 业务今日 / 本月（固定 UTC+8 口径）。
 *
 * 不能用 `new Date().toISOString().slice(0,10|7)`：那是 UTC 日期，UTC+8 凌晨
 * 00:00–08:00 会回落到昨天 / 上月，导致考勤默认日期、今日筛选、导出文件名等
 * 在每天的头 8 小时出错。这里与 beijingNow 同一口径：把时刻平移 +8h 后按 UTC
 * 字段读取，结果与浏览器所在时区无关。
 */
export function businessTodayYMD(now: Date = new Date()): string {
  const shifted = new Date(now.getTime() + BUSINESS_OFFSET_MS)
  const y = String(shifted.getUTCFullYear()).padStart(4, '0')
  const m = String(shifted.getUTCMonth() + 1).padStart(2, '0')
  const d = String(shifted.getUTCDate()).padStart(2, '0')
  return `${y}-${m}-${d}`
}

/** 业务本月（"YYYY-MM"），与 businessTodayYMD 同口径。 */
export function businessTodayYM(now: Date = new Date()): string {
  return businessTodayYMD(now).slice(0, 7)
}
