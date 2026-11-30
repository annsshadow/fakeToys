// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：权威选卡码的穷举解码边界与失败复盘的单字段缺失分支。
import { describe, it, expect } from 'vitest'
import { summarizeCardPicks, defeatReview } from './feedback'

describe('card_picks 权威编码的边界', () => {
  it('越界负码不被误算成取卡', () => {
    // PICK_CODE_BASE=3, PICK_CODE_MAX=19：-22 是最大合法码，-23 已越界。
    const s = summarizeCardPicks([-22, -23, -999, 0])
    // -22 解出 mask=7/take=-1：take<0 表示「弃掉掩码内的牌」，弃 3 张；-23/-999 越界忽略，0 是取卡。
    expect(s.taken).toBe(1)
    expect(s.skipped).toBe(0)
    expect(s.discarded).toBe(3)
    expect(s.total).toBe(4)
  })

  it('合法弃牌码按 popcount 计数，跳过码与弃零码区别对待', () => {
    const s = summarizeCardPicks([-1, -4, -6, 2])
    // -4 解出 take=1（取卡），-6 解出 take=-1（跳过），-1 是显式跳过，2 是取卡。
    expect(s.skipped).toBe(1)
    expect(s.taken).toBe(2)
    expect(s.discarded).toBe(0)
    expect(s.total).toBe(4)
  })
})

describe('defeatReview 单字段缺失时如实标注未上报', () => {
  it('只给击杀：漏怪与反应都写未上报，原因不臆造', () => {
    const v = defeatReview({ wave: 2, kills: 5, leaked: null, reactions: null })
    expect(v).toContain('漏怪 未上报，击杀 5')
    expect(v).toContain('反应未上报')
    expect(v).toContain('防线压力高于本局构筑承受力')
  })

  it('只给漏怪：击杀未上报，不用 0 冒充', () => {
    const v = defeatReview({ wave: null, kills: null, leaked: 9, reactions: 3 })
    expect(v).toContain('漏怪 9，击杀 未上报')
    expect(v).not.toContain('漏怪多于击杀')
  })

  it('总波次为 0 时不当作有效分母', () => {
    const v = defeatReview({ wave: 2, totalWaves: 0, kills: 1, leaked: 1, reactions: 1 })
    expect(v).toContain('第 2 波失守')
    expect(v).not.toContain('第 2/0 波失守')
  })

  it('单一元素与热量字段按真实数值展示', () => {
    const v = defeatReview({ wave: 1, kills: 1, leaked: 1, reactions: 1, heatMax: 80, elementsUsed: { fire: 2 } })
    expect(v).toContain('峰值热量')
    expect(v).toContain('仅焰 1 种元素')
  })
})
