// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 发起流程「部分失败」的跨页面续作记录（t27 建，t34 改多槽）。
 *
 * 建单成功、保存表单失败后，工作实例 id 必须跨页面保留，重试才能只重试保存。
 * 记录存在 uni storage 里，带 TTL 与一次性清理。
 *
 * t34 多槽：早期是单槽，用户先后发起两个流程时后者覆盖前者，回到第一个流程重试
 * 就会重复建单。现在按 processId 分槽（上限 MAX_PENDING_WORKS，超出淘汰最旧），
 * 读取时分别返回「最近一条」与「某流程的那条」，切换流程不会丢别的流程的续作。
 * 兼容 t27 的单条旧格式（读到即按一条记录处理，下次写入迁移成新结构）。
 */

export const PENDING_WORK_KEY = 'oa_pending_work'

/** 30 分钟：够处理网络抖动，又不让很久前的半成品一直挡住新的发起。 */
export const PENDING_WORK_TTL_MS = 30 * 60 * 1000

/** 单槽上限：同一用户最多保留几条未完成的发起记录（最旧的被淘汰）。 */
export const MAX_PENDING_WORKS = 5

export interface PendingWork {
  workId: string
  processId: string
  processName: string
  title: string
  savedAt: number
}

/** uni storage 的最小同步接口（便于 node 测试注入假实现）。 */
export interface SyncStorage {
  getStorageSync(key: string): unknown
  setStorageSync(key: string, value: unknown): void
  removeStorageSync(key: string): void
}

function parseRecord(raw: unknown): PendingWork | null {
  if (!raw || typeof raw !== 'object') return null
  const record = raw as Record<string, unknown>
  const workId = typeof record.workId === 'string' ? record.workId.trim() : ''
  const processId = typeof record.processId === 'string' ? record.processId.trim() : ''
  const savedAt = typeof record.savedAt === 'number' && Number.isFinite(record.savedAt) ? record.savedAt : Number.NaN
  if (!workId || !processId || !Number.isFinite(savedAt)) return null
  return {
    workId,
    processId,
    processName: typeof record.processName === 'string' ? record.processName : '',
    title: typeof record.title === 'string' ? record.title : '',
    savedAt,
  }
}

/** 兼容三种存储形态：{records:[]}（t34）、单条记录（t27）、数组。 */
function parseAll(raw: unknown): unknown[] {
  if (Array.isArray(raw)) return raw
  if (raw && typeof raw === 'object') {
    const records = (raw as { records?: unknown }).records
    if (Array.isArray(records)) return records
    return [raw]
  }
  return []
}

function isFresh(record: PendingWork, now: number): boolean {
  // 绝对差同时处理过期与「设备时钟回拨导致 savedAt 在未来」两种失效。
  return Math.abs(now - record.savedAt) <= PENDING_WORK_TTL_MS
}

function write(storage: SyncStorage, records: PendingWork[]): void {
  try {
    if (records.length === 0) storage.removeStorageSync(PENDING_WORK_KEY)
    else storage.setStorageSync(PENDING_WORK_KEY, { records })
  } catch {
    // storage 不可用时退化为页面内存行为，不阻塞发起。
  }
}

/**
 * 读取全部有效记录（按 savedAt 倒序）。
 * 过期 / 损坏的记录在读取时被清理，不会挡住下一次发起。
 */
export function readPendingWorks(storage: SyncStorage, now: number = Date.now()): PendingWork[] {
  let raw: unknown
  try {
    raw = storage.getStorageSync(PENDING_WORK_KEY)
  } catch {
    return []
  }
  const parsed = parseAll(raw).map(parseRecord)
  const fresh = parsed.filter((r): r is PendingWork => r !== null && isFresh(r, now)).sort((a, b) => b.savedAt - a.savedAt)
  // 同一流程只留最新一条（旧格式数组可能重复）。
  const seen = new Set<string>()
  const valid = fresh.filter((r) => (seen.has(r.processId) ? false : (seen.add(r.processId), true)))
  const legacyShape = raw !== undefined && raw !== null && !Array.isArray((raw as { records?: unknown })?.records)
  if (raw !== undefined && raw !== null && (legacyShape || valid.length !== parsed.length)) write(storage, valid)
  return valid
}

/** 最近一条续作记录（进入页面时恢复用）。 */
export function readPendingWork(
  storage: SyncStorage,
  processIdOrNow?: string | number,
  now: number = Date.now(),
): PendingWork | null {
  if (typeof processIdOrNow === 'string') {
    const processId = processIdOrNow
    return readPendingWorks(storage, now).find((r) => r.processId === processId) ?? null
  }
  const at = typeof processIdOrNow === 'number' ? processIdOrNow : now
  return readPendingWorks(storage, at)[0] ?? null
}

/** 写入（按 processId 覆盖）续作记录；超出上限时淘汰最旧的一条。 */
export function savePendingWork(
  storage: SyncStorage,
  record: Omit<PendingWork, 'savedAt'>,
  now: number = Date.now(),
): void {
  const rest = readPendingWorks(storage, now).filter((r) => r.processId !== record.processId)
  write(storage, [{ ...record, savedAt: now }, ...rest].slice(0, MAX_PENDING_WORKS))
}

/** 清除续作记录：传 processId 只清该流程，否则清空全部。 */
export function clearPendingWork(storage: SyncStorage, processId?: string, now: number = Date.now()): void {
  if (processId === undefined) {
    write(storage, [])
    return
  }
  write(storage, readPendingWorks(storage, now).filter((r) => r.processId !== processId))
}
