// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * 发起流程「部分失败」的跨页面续作记录（t27，接 t14）。
 *
 * t14 把已创建的工作实例 id 留在页面内存里：建单成功、保存表单失败后，
 * 用户离开 start 页（小程序返回栈 / H5 刷新 / 再次进入）就丢了，重试会再建
 * 一个工作实例。这里用 uni storage 持久化单槽记录，带 TTL 与一次性清理：
 * - 只在「已建单、未完成」时写入；
 * - 进入页面时读取并复用（同流程），换流程或彻底成功后清除；
 * - 过期 / 损坏的记录读取时顺手删除，不会挡住下一次发起。
 */

export const PENDING_WORK_KEY = 'oa_pending_work'

/** 30 分钟：够处理网络抖动，又不让很久前的半成品一直挡住新的发起。 */
export const PENDING_WORK_TTL_MS = 30 * 60 * 1000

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

function parse(raw: unknown): PendingWork | null {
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

/** 读取未过期的续作记录；过期 / 损坏的记录顺手删除并返回 null。 */
export function readPendingWork(storage: SyncStorage, now: number = Date.now()): PendingWork | null {
  let raw: unknown
  try {
    raw = storage.getStorageSync(PENDING_WORK_KEY)
  } catch {
    return null
  }
  const record = parse(raw)
  if (!record) {
    if (raw !== undefined && raw !== null && raw !== '') clearPendingWork(storage)
    return null
  }
  // 用绝对差同时处理过期与「设备时钟回拨导致 savedAt 在未来」两种失效。
  if (Math.abs(now - record.savedAt) > PENDING_WORK_TTL_MS) {
    clearPendingWork(storage)
    return null
  }
  return record
}

/** 写入（覆盖）续作记录：单槽设计，后一次部分失败覆盖前一次。 */
export function savePendingWork(
  storage: SyncStorage,
  record: Omit<PendingWork, 'savedAt'>,
  now: number = Date.now(),
): void {
  try {
    storage.setStorageSync(PENDING_WORK_KEY, { ...record, savedAt: now })
  } catch {
    // storage 不可用时退化为 t14 的页面内存行为，不阻塞发起。
  }
}

/** 清除续作记录（换流程 / 彻底成功 / 过期）。 */
export function clearPendingWork(storage: SyncStorage): void {
  try {
    storage.removeStorageSync(PENDING_WORK_KEY)
  } catch {
    // 同上：清理失败不影响业务。
  }
}
