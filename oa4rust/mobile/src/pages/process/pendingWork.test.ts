// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t27 · 建单幂等持久化：部分失败的已创建实例跨页面可复用、过期可清理。
 */
import { describe, expect, it } from 'vitest'
import {
  PENDING_WORK_KEY,
  PENDING_WORK_TTL_MS,
  clearPendingWork,
  readPendingWork,
  savePendingWork,
  type SyncStorage,
} from './pendingWork'

function fakeStorage(seed: Record<string, unknown> = {}): SyncStorage & { data: Map<string, unknown> } {
  const data = new Map<string, unknown>(Object.entries(seed))
  return {
    data,
    getStorageSync: (key) => data.get(key),
    setStorageSync: (key, value) => void data.set(key, value),
    removeStorageSync: (key) => void data.delete(key),
  }
}

const record = { workId: 'work-1', processId: 'process-1', processName: '差旅报销', title: '10 月差旅' }

describe('pendingWork 跨页面续作记录（t27）', () => {
  it('页面 A 写入后，页面 B 能读到同一条记录（跨页面复用）', () => {
    const storage = fakeStorage()
    savePendingWork(storage, record, 1_000)
    const restored = readPendingWork(storage, 2_000)
    expect(restored).toEqual({ ...record, savedAt: 1_000 })
  })

  it('超过 TTL 的记录读取即失效并被删除，不会挡住下一次发起', () => {
    const storage = fakeStorage()
    savePendingWork(storage, record, 1_000)
    expect(readPendingWork(storage, 1_000 + PENDING_WORK_TTL_MS + 1)).toBeNull()
    expect(storage.data.has(PENDING_WORK_KEY)).toBe(false)
  })

  it('设备时钟回拨（savedAt 在未来）同样按过期处理', () => {
    const storage = fakeStorage({ [PENDING_WORK_KEY]: { ...record, savedAt: 9_000_000 } })
    expect(readPendingWork(storage, 1_000)).toBeNull()
    expect(storage.data.has(PENDING_WORK_KEY)).toBe(false)
  })

  it('损坏 / 缺字段的记录读取时清理', () => {
    for (const bad of [{ workId: 'w' }, { ...record, workId: '  ' }, 'not-an-object', { ...record, savedAt: 'x' }]) {
      const storage = fakeStorage({ [PENDING_WORK_KEY]: bad })
      expect(readPendingWork(storage, 1_000)).toBeNull()
      expect(storage.data.has(PENDING_WORK_KEY)).toBe(false)
    }
  })

  it('彻底成功后清除；storage 抛异常时不阻塞业务', () => {
    const storage = fakeStorage()
    savePendingWork(storage, record, 1_000)
    clearPendingWork(storage)
    expect(readPendingWork(storage, 2_000)).toBeNull()

    const broken: SyncStorage = {
      getStorageSync: () => {
        throw new Error('storage unavailable')
      },
      setStorageSync: () => {
        throw new Error('storage unavailable')
      },
      removeStorageSync: () => {
        throw new Error('storage unavailable')
      },
    }
    expect(() => savePendingWork(broken, record)).not.toThrow()
    expect(() => clearPendingWork(broken)).not.toThrow()
    expect(readPendingWork(broken)).toBeNull()
  })
})
