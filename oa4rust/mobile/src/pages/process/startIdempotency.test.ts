// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t31 · 发起流程建单幂等键的持久化单元测试。
 * 失败重试必须复用同键，成功 / 实例失效后清键，使下一次发起建新单。
 */
import { describe, expect, it, vi } from 'vitest'
import {
  MAX_START_IDEMPOTENCY,
  START_IDEMPOTENCY_KEY,
  START_IDEMPOTENCY_TTL_MS,
  clearStartIdempotencyKey,
  getOrCreateStartIdempotencyKey,
  type SyncStorage,
} from './startIdempotency'

function fakeStorage(): SyncStorage & { data: Map<string, unknown> } {
  const data = new Map<string, unknown>()
  return {
    data,
    getStorageSync: (k: string) => data.get(k),
    setStorageSync: (k: string, v: unknown) => void data.set(k, v),
    removeStorageSync: (k: string) => void data.delete(k),
  }
}

describe('startWork 建单幂等键（t31）', () => {
  it('同一流程重复取键返回同一个键（失败重试复用）', () => {
    const s = fakeStorage()
    const a = getOrCreateStartIdempotencyKey(s, 'p-1', 1000)
    const b = getOrCreateStartIdempotencyKey(s, 'p-1', 2000)
    expect(a).toBeTruthy()
    expect(b).toBe(a)
  })

  it('不同流程返回不同键', () => {
    const s = fakeStorage()
    const a = getOrCreateStartIdempotencyKey(s, 'p-1', 1000)
    const b = getOrCreateStartIdempotencyKey(s, 'p-2', 1000)
    expect(a).not.toBe(b)
  })

  it('清除后重新取键得到新键（下一次发起建新单）', () => {
    const s = fakeStorage()
    const a = getOrCreateStartIdempotencyKey(s, 'p-1', 1000)
    clearStartIdempotencyKey(s, 'p-1', 1500)
    const b = getOrCreateStartIdempotencyKey(s, 'p-1', 2000)
    expect(b).not.toBe(a)
  })

  it('过期键被忽略并生成新键', () => {
    const s = fakeStorage()
    const a = getOrCreateStartIdempotencyKey(s, 'p-1', 1000)
    const b = getOrCreateStartIdempotencyKey(s, 'p-1', 1000 + START_IDEMPOTENCY_TTL_MS + 1)
    expect(b).not.toBe(a)
  })

  it('超过槽位上限时淘汰最旧', () => {
    const s = fakeStorage()
    for (let i = 0; i < MAX_START_IDEMPOTENCY + 2; i++) {
      getOrCreateStartIdempotencyKey(s, 'p-' + i, 1000 + i)
    }
    const stored = s.data.get(START_IDEMPOTENCY_KEY) as { records: Array<{ processId: string }> }
    expect(stored.records.length).toBe(MAX_START_IDEMPOTENCY)
    expect(stored.records.some((r) => r.processId === 'p-0')).toBe(false)
  })

  it('storage 读写异常不阻塞发起', () => {
    const s: SyncStorage = {
      getStorageSync: () => { throw new Error('boom') },
      setStorageSync: () => { throw new Error('boom') },
      removeStorageSync: () => { throw new Error('boom') },
    }
    expect(() => getOrCreateStartIdempotencyKey(s, 'p-1')).not.toThrow()
    expect(() => clearStartIdempotencyKey(s, 'p-1')).not.toThrow()
  })

  it('空 processId 返回空串（不发起无主建单）', () => {
    const s = fakeStorage()
    expect(getOrCreateStartIdempotencyKey(s, '   ')).toBe('')
  })
})

describe('startIdempotency 容错与退化路径', () => {
  it('存储内容损坏或字段缺失时忽略并生成新键', () => {
    const s = fakeStorage()
    s.data.set(START_IDEMPOTENCY_KEY, [
      null,
      'bad',
      42,
      {},
      { processId: 'p-1', key: 'k', savedAt: Number.NaN },
      { processId: '  ', key: 'k', savedAt: 1000 },
      { processId: 'p-1', key: '', savedAt: 1000 },
      { processId: 'p-1', key: 'k', savedAt: '1000' },
    ])
    const key = getOrCreateStartIdempotencyKey(s, 'p-1', 1000)
    expect(key).toBeTruthy()
    expect(key).not.toBe('k')
    const stored = s.data.get(START_IDEMPOTENCY_KEY) as { records: Array<{ processId: string; key: string }> }
    expect(stored.records).toHaveLength(1)
    expect(stored.records[0]).toMatchObject({ processId: 'p-1', key })
  })

  it('存储为 {records: 非数组} 或标量时按空处理', () => {
    const s = fakeStorage()
    s.data.set(START_IDEMPOTENCY_KEY, { records: 'oops' })
    expect(getOrCreateStartIdempotencyKey(s, 'p-1', 1000)).toBeTruthy()
    s.data.set(START_IDEMPOTENCY_KEY, 'oops')
    expect(getOrCreateStartIdempotencyKey(s, 'p-2', 1000)).toBeTruthy()
  })

  it('同进程多条记录只保留最新一条（按 savedAt 去重）', () => {
    const s = fakeStorage()
    s.data.set(START_IDEMPOTENCY_KEY, {
      records: [
        { processId: 'p-1', key: 'old', savedAt: 1000 },
        { processId: 'p-1', key: 'new', savedAt: 2000 },
        { processId: 'p-2', key: 'other', savedAt: 1500 },
      ],
    })
    expect(getOrCreateStartIdempotencyKey(s, 'p-1', 2500)).toBe('new')
  })

  it('未来时间戳（时钟回拨）在 TTL 内仍有效，超出 TTL 失效', () => {
    const s = fakeStorage()
    s.data.set(START_IDEMPOTENCY_KEY, { records: [{ processId: 'p-1', key: 'future', savedAt: 100000 }] })
    expect(getOrCreateStartIdempotencyKey(s, 'p-1', 100000 - START_IDEMPOTENCY_TTL_MS + 1)).toBe('future')
    const fresh = getOrCreateStartIdempotencyKey(s, 'p-1', 100000 + START_IDEMPOTENCY_TTL_MS + 1)
    expect(fresh).not.toBe('future')
  })

  it('缺少 crypto.getRandomValues 时退化到时间戳+随机数生成键', () => {
    vi.stubGlobal('crypto', {})
    try {
      const s = fakeStorage()
      const key = getOrCreateStartIdempotencyKey(s, 'p-1', 1000)
      expect(key.startsWith('w-')).toBe(true)
      expect(key).not.toContain('undefined')
    } finally {
      vi.unstubAllGlobals()
    }
  })

  it('清除时空白 processId 不动存储；清除不存在的流程保持其他记录', () => {
    const s = fakeStorage()
    const a = getOrCreateStartIdempotencyKey(s, 'p-1', 1000)
    clearStartIdempotencyKey(s, '   ', 1100)
    expect(getOrCreateStartIdempotencyKey(s, 'p-1', 1200)).toBe(a)
    clearStartIdempotencyKey(s, 'p-2', 1300)
    expect(getOrCreateStartIdempotencyKey(s, 'p-1', 1400)).toBe(a)
  })
})
