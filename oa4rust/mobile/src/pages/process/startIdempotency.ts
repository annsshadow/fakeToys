// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * 发起流程的建单幂等键（t31）。
 *
 * startWork 分两步：POST 建工作实例 → PUT 保存表单。服务端已建单但响应丢失时，
 * 客户端拿不到实例 id，createdWorkId 救不了；重试会再建一单。这里在调用 startWork
 * 前生成稳定键持久化，重试复用同键；服务端按 (creator, idempotency_key) 去重返回原单。
 * 成功 / 实例失效后清键，下一次发起得到新键、建新单。
 *
 * 与 pendingWork 同构：按 processId 分槽、带 TTL、storage 异常容错，Node 测试可注入假实现。
 */

export const START_IDEMPOTENCY_KEY = 'oa_start_idempotency'

/** 30 分钟：覆盖网络抖动窗口，又不让废弃键长期占用幂等槽。 */
export const START_IDEMPOTENCY_TTL_MS = 30 * 60 * 1000

/** 单用户最多保留几条流程的建单键（超出淘汰最旧）。 */
export const MAX_START_IDEMPOTENCY = 5

/** uni storage 的最小同步接口（便于 node 测试注入假实现）。 */
export interface SyncStorage {
  getStorageSync(key: string): unknown
  setStorageSync(key: string, value: unknown): void
  removeStorageSync(key: string): void
}

interface IdempotencyRecord {
  processId: string
  key: string
  savedAt: number
}

function parseRecord(raw: unknown): IdempotencyRecord | null {
  if (!raw || typeof raw !== 'object') return null
  const record = raw as Record<string, unknown>
  const processId = typeof record.processId === 'string' ? record.processId.trim() : ''
  const key = typeof record.key === 'string' ? record.key.trim() : ''
  const savedAt = typeof record.savedAt === 'number' && Number.isFinite(record.savedAt) ? record.savedAt : Number.NaN
  if (!processId || !key || !Number.isFinite(savedAt)) return null
  return { processId, key, savedAt }
}

function parseAll(raw: unknown): unknown[] {
  if (Array.isArray(raw)) return raw
  if (raw && typeof raw === 'object') {
    const records = (raw as { records?: unknown }).records
    if (Array.isArray(records)) return records
  }
  return []
}

function isFresh(record: IdempotencyRecord, now: number): boolean {
  // 绝对差同时处理过期与设备时钟回拨导致 savedAt 在未来的失效。
  return Math.abs(now - record.savedAt) <= START_IDEMPOTENCY_TTL_MS
}

function readFresh(storage: SyncStorage, now: number): IdempotencyRecord[] {
  let raw: unknown
  try {
    raw = storage.getStorageSync(START_IDEMPOTENCY_KEY)
  } catch {
    return []
  }
  const parsed = parseAll(raw).map(parseRecord)
  const fresh = parsed
    .filter((r): r is IdempotencyRecord => r !== null && isFresh(r, now))
    .sort((a, b) => b.savedAt - a.savedAt)
  const seen = new Set<string>()
  return fresh.filter((r) => (seen.has(r.processId) ? false : (seen.add(r.processId), true))).slice(0, MAX_START_IDEMPOTENCY)
}

function write(storage: SyncStorage, records: IdempotencyRecord[]): void {
  try {
    if (records.length === 0) storage.removeStorageSync(START_IDEMPOTENCY_KEY)
    else storage.setStorageSync(START_IDEMPOTENCY_KEY, { records })
  } catch {
    // storage 不可用时退化为页面内存行为，不阻塞发起。
  }
}

function generateKey(): string {
  const g = globalThis as { crypto?: { getRandomValues?: (a: Uint8Array) => void } }
  if (g.crypto && typeof g.crypto.getRandomValues === 'function') {
    const buf = new Uint8Array(16)
    g.crypto.getRandomValues(buf)
    return 'w-' + Array.from(buf, (b) => b.toString(16).padStart(2, '0')).join('')
  }
  return 'w-' + Date.now().toString(36) + '-' + Math.random().toString(36).slice(2, 10)
}

/** 取（或首次生成）该流程的建单键；同一进程在 TTL 内重复取返回同键。 */
export function getOrCreateStartIdempotencyKey(storage: SyncStorage, processId: string, now: number = Date.now()): string {
  const pid = (processId ?? '').trim()
  if (!pid) return ''
  const existing = readFresh(storage, now).find((r) => r.processId === pid)
  if (existing) return existing.key
  const key = generateKey()
  const rest = readFresh(storage, now).filter((r) => r.processId !== pid)
  write(storage, [{ processId: pid, key, savedAt: now }, ...rest].slice(0, MAX_START_IDEMPOTENCY))
  return key
}

/** 清除该流程的建单键：成功 / 实例失效后调用，使下一次发起建新单。 */
export function clearStartIdempotencyKey(storage: SyncStorage, processId: string, now: number = Date.now()): void {
  const pid = (processId ?? '').trim()
  if (!pid) return
  write(storage, readFresh(storage, now).filter((r) => r.processId !== pid))
}
