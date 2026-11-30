// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：时间预算遇到缺省/非法字段时的诚实兜底，不编造锚点。
import { describe, it, expect } from 'vitest'
import { scoreTimeBudget } from './score'

describe('scoreTimeBudget 缺省与非法字段', () => {
  it('波次缺 spawns、数值字段缺失按 0 处理，锚点只按真实波次求和', () => {
    // 第一波没有 spawns；第二波首只是零时长，末只在 delay+interval=600ms。
    const v = scoreTimeBudget({
      waves: [
        {},
        { spawns: [{}, { count: 2, interval: 500, delay: 600 }] },
      ],
    } as never, 0)
    expect(v).not.toBeNull()
    expect(v!.anchorSec).toBe(9)
    expect(v!.remainingSec).toBe(9)
  })

  it('没有可求和的波次或时长不足 1 秒时，锚点不可能为正，返回 null', () => {
    expect(scoreTimeBudget({ waves: [{}] }, 0)).toBeNull()
    expect(scoreTimeBudget({ waves: [{ spawns: [] }] } as never, 0)).toBeNull()
    // 999ms 向下取整是 0 秒，乘 0.9 仍是 0 —— 不能伪造 1 秒锚点。
    expect(scoreTimeBudget({ waves: [{ spawns: [{ count: 2, interval: 999, delay: 0 }] }] } as never, 0)).toBeNull()
  })
})
