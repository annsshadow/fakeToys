// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * C13 客户端埋点单一出口。
 *
 * 判据（与 telemetry.test.ts 对拍）：
 *  - 恰好 10 个白名单事件；未知事件在客户端即丢弃；
 *  - 唯一网络出口是 api/client.ts 的 request('/events/batch')——本文件
 *    只调用一次 request，不自己拼 Host 或凭证头；
 *  - 隐私白名单：只带白名单属性键，凭证/设备指纹/精确位置/昵称/replay_hash
 *    在裁剪阶段被剥掉（服务端再做一次二次裁剪，不信任客户端）；
 *  - 本地环形队列最多 200 条；一次 flush 最多 50 条；
 *  - 上报失败静默丢弃（不 reject、不重试风暴），绝不阻断战斗/签到主链路。
 *
 * 队列与限速状态是模块级的：全应用只有这一份出口。
 */
import { request, hasUsableToken } from '@/api/client'

/** 10 个白名单事件名（顺序即契约口径） */
export const TELEMETRY_EVENTS = [
  'app_open',
  'page_view',
  'battle_start',
  'battle_end',
  'battle_abandon',
  'energy_block',
  'shop_view',
  'purchase',
  'signin',
  'error',
] as const

export type TelemetryEventName = (typeof TELEMETRY_EVENTS)[number]

/** 每个事件允许的属性键（白名单）。不在表里的键一律丢弃。 */
const ALLOWED_PROPS: Record<TelemetryEventName, ReadonlySet<string>> = {
  app_open: new Set(['session_id', 'config_version']),
  page_view: new Set(['page']),
  battle_start: new Set(['level_id', 'token_id', 'seed_prefix', 'build_hash']),
  battle_end: new Set(['token_id', 'level_id', 'result', 'duration_ms', 'reactions_used']),
  battle_abandon: new Set(['token_id', 'reason']),
  energy_block: new Set(['level_id']),
  shop_view: new Set(['page']),
  purchase: new Set(['item_id', 'result']),
  signin: new Set(['day_index']),
  error: new Set(['error_code', 'path', 'http_status']),
}

/** 全局禁用词：任何属性键命中即整键丢弃（即便出现在白名单里也要再过一遍）。 */
const DENIED_KEY_FRAGMENTS = [
  'token',
  'authorization',
  'password',
  'secret',
  'device',
  'fingerprint',
  'imei',
  'latitude',
  'longitude',
  'location',
  'nickname',
  'replay_hash',
]

const MAX_QUEUE = 200
const MAX_BATCH = 50
/** 属性值字节预算（UTF-8 字节，与服务端 telemetry.go 的 64 字节截断一致）。 */
const MAX_VALUE_LEN = 64
const utf8Encoder = typeof TextEncoder !== 'undefined' ? new TextEncoder() : null
const utf8Decoder = typeof TextDecoder !== 'undefined' ? new TextDecoder('utf-8') : null

/**
 * 按 UTF-8 字节预算截断且不切开码点（对应服务端 !utf8.RuneStart(v[cut]) 回退）。
 * 无 TextEncoder/TextDecoder 的环境退化为按码元截取，保证不崩。
 */
function truncateUtf8Bytes(v: string, maxBytes: number): string {
  if (!utf8Encoder || !utf8Decoder) return v.slice(0, maxBytes)
  const bytes = utf8Encoder.encode(v)
  if (bytes.length <= maxBytes) return v
  let cut = maxBytes
  while (cut > 0 && (bytes[cut] & 0xc0) === 0x80) cut--
  return utf8Decoder.decode(bytes.subarray(0, cut))
}
const STORAGE_KEY = 'lyp_events_q'

export interface TelemetryEvent {
  event: string
  props: Record<string, string>
  ts: number
  event_id: string
}

let queue: TelemetryEvent[] = []
let seq = 0

function makeEventID(): string {
  seq += 1
  return `${Date.now().toString(36)}-${seq.toString(36)}-${Math.random().toString(36).slice(2, 8)}`
}

function isAllowedName(name: string): name is TelemetryEventName {
  return (TELEMETRY_EVENTS as readonly string[]).indexOf(name) !== -1
}

/** 属性裁剪：白名单键 + 禁用词 + 值长度上限 + 只接受标量。 */
function sanitizeProps(name: TelemetryEventName, input: Record<string, unknown>): Record<string, string> {
  const out: Record<string, string> = {}
  const allowed = ALLOWED_PROPS[name]
  for (const [key, value] of Object.entries(input ?? {})) {
    const lower = key.toLowerCase()
    if (!allowed.has(key)) continue
    if (DENIED_KEY_FRAGMENTS.some((frag) => lower.includes(frag))) continue
    if (typeof value !== 'string' && typeof value !== 'number' && typeof value !== 'boolean') continue
    const v = String(value)
    out[key] = truncateUtf8Bytes(v, MAX_VALUE_LEN)
  }
  return out
}

function loadQueue(): void {
  try {
    const raw = uni.getStorageSync(STORAGE_KEY)
    if (typeof raw === 'string' && raw) {
      const parsed = JSON.parse(raw) as unknown
      if (Array.isArray(parsed)) {
        queue = parsed.filter(
          (e): e is TelemetryEvent =>
            e !== null &&
            typeof e === 'object' &&
            typeof (e as TelemetryEvent).event === 'string' &&
            isAllowedName((e as TelemetryEvent).event),
        ).slice(-MAX_QUEUE)
      }
    }
  } catch {
    queue = []
  }
}

function saveQueue(): void {
  try {
    uni.setStorageSync(STORAGE_KEY, JSON.stringify(queue))
  } catch {
    /* 存储不可用：本次会话内存队列仍然有效 */
  }
}

/** 埋点入队。任何异常都被吞掉——埋点永不阻断游戏。 */
export function track(name: string, props: Record<string, unknown> = {}): void {
  try {
    if (!isAllowedName(name)) return
    const event: TelemetryEvent = {
      event: name,
      props: sanitizeProps(name, props),
      ts: Date.now(),
      event_id: makeEventID(),
    }
    queue.push(event)
    if (queue.length > MAX_QUEUE) queue = queue.slice(-MAX_QUEUE)
    saveQueue()
  } catch {
    /* 静默丢弃 */
  }
}

/**
 * 批量上报。成功/失败都清空已发批次（失败静默丢弃，不重试风暴）。
 * 未登录（无可用令牌）时不发请求、事件留在队列等下次。
 */
export async function flush(): Promise<void> {
  if (queue.length === 0 || !hasUsableToken()) return
  const batch = queue.slice(0, MAX_BATCH)
  try {
    await request(API_PATH, { method: 'POST', body: { events: batch } })
  } catch {
    /* 上报失败静默丢弃：不阻断战斗、不重试 */
  } finally {
    queue = queue.slice(batch.length)
    saveQueue()
  }
}

/** 批量上报的协议路径（供单一出口守卫与测试引用）。 */
const API_PATH = '/events/batch'

/** 测试与运维用：当前内存队列深度。 */
export function telemetryQueueSize(): number {
  return queue.length
}

/** 测试用：队列快照（避免外部改动内部数组）。 */
export function telemetryEvents(): TelemetryEvent[] {
  return queue.map((e) => ({ ...e, props: { ...e.props } }))
}

/** 测试用：清空队列与持久化副本。 */
export function resetTelemetry(): void {
  queue = []
  saveQueue()
}

/** 白名单事件名列表（副本），用于契约测试。 */
export function telemetryEventNames(): string[] {
  return [...TELEMETRY_EVENTS]
}

// 启动时恢复队列（无存储/坏数据都安全）
loadQueue()
