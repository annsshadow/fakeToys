// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * t34 · 续作记录多槽：先后发起两个流程时不再互相覆盖，TTL / 上限 / 清理各自独立。
 */
import { describe, expect, it } from 'vitest'
import {
  MAX_PENDING_PAYLOAD_CHARS,
  MAX_PENDING_WORKS,
  PENDING_WORK_KEY,
  PENDING_WORK_TTL_MS,
  clearPendingWork,
  readPendingWork,
  readPendingWorks,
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

const rec = (n: number, extra: Record<string, string> = {}) => ({
  workId: 'work-' + n,
  processId: 'process-' + n,
  processName: '流程' + n,
  title: '标题' + n,
  ...extra,
})

describe('pendingWork 多槽（t34）', () => {
  it('不同流程各自保留，读取按最近优先且可按流程取回', () => {
    const storage = fakeStorage()
    savePendingWork(storage, rec(1), 1_000)
    savePendingWork(storage, rec(2), 2_000)
    const all = readPendingWorks(storage, 2_500)
    expect(all.map((r) => r.workId)).toEqual(['work-2', 'work-1'])
    expect(readPendingWork(storage, 'process-1', 2_500)?.workId).toBe('work-1')
    expect(readPendingWork(storage, 'process-2', 2_500)?.workId).toBe('work-2')
    expect(readPendingWork(storage, 2_500)?.workId, '默认取最近一条').toBe('work-2')
  })

  it('同一流程再次失败只覆盖自己的槽，不动别的流程', () => {
    const storage = fakeStorage()
    savePendingWork(storage, rec(1), 1_000)
    savePendingWork(storage, rec(2), 2_000)
    savePendingWork(storage, { ...rec(1), workId: 'work-1b' }, 3_000)
    expect(readPendingWorks(storage, 3_500).map((r) => r.workId)).toEqual(['work-1b', 'work-2'])
  })

  it('超过上限淘汰最旧的一条', () => {
    const storage = fakeStorage()
    for (let i = 1; i <= MAX_PENDING_WORKS + 1; i++) savePendingWork(storage, rec(i), i * 1_000)
    const all = readPendingWorks(storage, (MAX_PENDING_WORKS + 1) * 1_000 + 1)
    expect(all.length).toBe(MAX_PENDING_WORKS)
    expect(all.some((r) => r.processId === 'process-1'), '最旧的被淘汰').toBe(false)
    expect(all[0].processId).toBe('process-' + (MAX_PENDING_WORKS + 1))
  })

  it('TTL 按条独立：过期只清过期那条', () => {
    const storage = fakeStorage()
    savePendingWork(storage, rec(1), 1_000)
    savePendingWork(storage, rec(2), 1_000 + PENDING_WORK_TTL_MS)
    const all = readPendingWorks(storage, 1_000 + PENDING_WORK_TTL_MS + 1)
    expect(all.map((r) => r.processId)).toEqual(['process-2'])
  })

  it('兼容 t27 的单条旧格式，并在读取时迁移成多槽结构', () => {
    const storage = fakeStorage({ [PENDING_WORK_KEY]: { ...rec(1), savedAt: 1_000 } })
    expect(readPendingWorks(storage, 2_000).map((r) => r.workId)).toEqual(['work-1'])
    expect((storage.data.get(PENDING_WORK_KEY) as { records?: unknown[] }).records?.length).toBe(1)
  })

  it('损坏条目 / 重复流程被清理去重', () => {
    const storage = fakeStorage({
      [PENDING_WORK_KEY]: {
        records: [{ ...rec(1), savedAt: 1_000 }, { ...rec(1), workId: 'work-1-old', savedAt: 900 }, { workId: 'x' }, 'bad'],
      },
    })
    const all = readPendingWorks(storage, 2_000)
    expect(all.map((r) => r.workId)).toEqual(['work-1'])
    expect((storage.data.get(PENDING_WORK_KEY) as { records?: unknown[] }).records?.length).toBe(1)
  })

  it('设备时钟回拨（savedAt 在未来）按过期处理，不常驻', () => {
    const storage = fakeStorage({ [PENDING_WORK_KEY]: { records: [{ ...rec(1), savedAt: 9_000_000 }] } })
    expect(readPendingWorks(storage, 1_000)).toEqual([])
    expect(storage.data.has(PENDING_WORK_KEY), '过期记录必须被删除').toBe(false)
  })

  it('读路径也封顶 MAX_PENDING_WORKS，旧数据/被篡改 storage 不会超过上限', () => {
    const records = Array.from({ length: MAX_PENDING_WORKS + 3 }, (_, i) => ({ ...rec(i + 1), savedAt: (i + 1) * 1_000 }))
    const storage = fakeStorage({ [PENDING_WORK_KEY]: { records } })
    const all = readPendingWorks(storage, 20_000)
    expect(all.length).toBe(MAX_PENDING_WORKS)
    expect(all[0].processId, '保留最新的').toBe('process-' + (MAX_PENDING_WORKS + 3))
    const persisted = (storage.data.get(PENDING_WORK_KEY) as { records?: unknown[] }).records
    expect(persisted?.length, '回写后的存储也必须封顶').toBe(MAX_PENDING_WORKS)
  })

  it('表单值与附件引用可跨页面恢复', () => {
    const storage = fakeStorage()
    savePendingWork(
      storage,
      { ...rec(1), values: { f1: '出差', f2: '' }, attachments: { f3: [{ id: 'att-1', name: '发票.pdf' }] } },
      1_000,
    )
    const restored = readPendingWork(storage, 'process-1', 2_000)
    expect(restored?.values).toEqual({ f1: '出差', f2: '' })
    expect(restored?.attachments).toEqual({ f3: [{ id: 'att-1', name: '发票.pdf' }] })
    expect(restored?.payloadDropped).toBeUndefined()
  })

  it('业务内容超限时只保留实例 id，并显式标记 payloadDropped', () => {
    const storage = fakeStorage()
    savePendingWork(storage, { ...rec(1), values: { big: 'x'.repeat(MAX_PENDING_PAYLOAD_CHARS) } }, 1_000)
    const restored = readPendingWork(storage, 'process-1', 2_000)
    expect(restored?.workId, '实例 id 仍可复用').toBe('work-1')
    expect(restored?.values).toBeUndefined()
    expect(restored?.payloadDropped, '页面必须据此提示重填').toBe(true)
  })

  it('载荷上限按 UTF-16 码元计，不是 UTF-8 字节（中文不被误判成 3 倍）', () => {
    // 若按 UTF-8 字节，MAX-200 个汉字会被当成 3*(MAX-200) 直接丢弃。
    const cjkUnder = '中'.repeat(MAX_PENDING_PAYLOAD_CHARS - 200)
    const kept = fakeStorage()
    savePendingWork(kept, { ...rec(1), values: { f1: cjkUnder } }, 1_000)
    expect(readPendingWork(kept, 'process-1', 2_000)?.values?.f1?.length).toBe(cjkUnder.length)

    const over = fakeStorage()
    savePendingWork(over, { ...rec(1), values: { f1: '中'.repeat(MAX_PENDING_PAYLOAD_CHARS) } }, 1_000)
    expect(readPendingWork(over, 'process-1', 2_000)?.payloadDropped).toBe(true)
  })

  it('没有业务内容的记录读取时也标记需重填，不静默空白保存', () => {
    const storage = fakeStorage()
    savePendingWork(storage, rec(1), 1_000)
    expect(readPendingWork(storage, 'process-1', 2_000)?.payloadDropped).toBe(true)
  })

  it('损坏的值 / 附件被清洗（非字符串值、无 id 附件），实例 id 不受影响', () => {
    const storage = fakeStorage({
      [PENDING_WORK_KEY]: {
        records: [
          {
            ...rec(1),
            savedAt: 1_000,
            values: { ok: 'v', bad: 3, nested: { a: 1 } },
            attachments: { f1: [{ id: 'att-1', name: 'a.pdf' }, { name: 'no-id' }, 'bad'], f2: 'not-array' },
          },
        ],
      },
    })
    const restored = readPendingWork(storage, 'process-1', 2_000)
    expect(restored?.workId).toBe('work-1')
    expect(restored?.values).toEqual({ ok: 'v' })
    expect(restored?.attachments).toEqual({ f1: [{ id: 'att-1', name: 'a.pdf' }] })
  })

  it('按流程清除只删自己，清空删全部；storage 异常不阻塞业务', () => {
    const storage = fakeStorage()
    savePendingWork(storage, rec(1), 1_000)
    savePendingWork(storage, rec(2), 2_000)
    clearPendingWork(storage, 'process-1', 2_500)
    expect(readPendingWorks(storage, 2_500).map((r) => r.processId)).toEqual(['process-2'])
    clearPendingWork(storage)
    expect(storage.data.has(PENDING_WORK_KEY)).toBe(false)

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
    expect(() => savePendingWork(broken, rec(1))).not.toThrow()
    expect(() => clearPendingWork(broken)).not.toThrow()
    expect(readPendingWorks(broken)).toEqual([])
  })
})
