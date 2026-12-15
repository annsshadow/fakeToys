// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, it } from 'vitest'
import { describeBatchOutcome, runTwinBatch } from './twinBatch'

describe('runTwinBatch（allSettled，不吞错）', () => {
  it('全部成功：okCount 正确，无失败消息', async () => {
    const outcome = await runTwinBatch([Promise.resolve('a'), Promise.resolve('b')])
    expect(outcome).toEqual({ total: 2, okCount: 2, failedCount: 0, failedMessages: [] })
  })

  it('部分失败：分别计数，失败原因转成文案', async () => {
    const outcome = await runTwinBatch([Promise.resolve('ok'), Promise.reject(new Error('网络异常'))])
    expect(outcome.total).toBe(2)
    expect(outcome.okCount).toBe(1)
    expect(outcome.failedCount).toBe(1)
    expect(outcome.failedMessages).toHaveLength(1)
    expect(outcome.failedMessages[0]).toBeTruthy()
  })

  it('全部失败不得报「已提交」', async () => {
    const outcome = await runTwinBatch([Promise.reject(new Error('a')), Promise.reject(new Error('b'))])
    expect(outcome.okCount).toBe(0)
    expect(outcome.failedCount).toBe(2)
    expect(describeBatchOutcome('孪生端点', outcome).tone).toBe('error')
  })

  it('空请求列表也收敛成可判定结果', async () => {
    const outcome = await runTwinBatch([])
    expect(outcome.total).toBe(0)
    expect(describeBatchOutcome('孪生端点', outcome).tone).toBe('error')
  })
})

describe('describeBatchOutcome（用户可判断的一句话）', () => {
  const outcome = (total: number, okCount: number, failedCount: number, failedMessages: string[] = []) => ({
    total,
    okCount,
    failedCount,
    failedMessages,
  })

  it('无请求 → error', () => {
    expect(describeBatchOutcome('测试', outcome(0, 0, 0))).toEqual({
      tone: 'error',
      message: '测试：没有可提交的请求',
    })
  })

  it('全成功 → success，含成功条数', () => {
    expect(describeBatchOutcome('保存', outcome(3, 3, 0))).toEqual({
      tone: 'success',
      message: '保存：3 条已提交',
    })
  })

  it('全失败且无具体消息 → error', () => {
    expect(describeBatchOutcome('删除', outcome(2, 0, 2))).toEqual({
      tone: 'error',
      message: '删除：2 条全部失败',
    })
  })

  it('全失败带首条原因 → error 并附原因', () => {
    expect(describeBatchOutcome('删除', outcome(2, 0, 2, ['无权限'])).message).toBe('删除：2 条全部失败（无权限）')
  })

  it('部分失败 → warning，含成功/失败条数与首条原因', () => {
    expect(describeBatchOutcome('同步', outcome(3, 2, 1, ['超时']))).toEqual({
      tone: 'warning',
      message: '同步：成功 2 条 / 失败 1 条（超时）',
    })
  })

  it('部分失败但无具体消息 → warning 不附原因括号', () => {
    expect(describeBatchOutcome('同步', outcome(3, 2, 1)).message).toBe('同步：成功 2 条 / 失败 1 条')
  })
})
