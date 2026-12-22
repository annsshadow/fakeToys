// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * t535 ③ 元素反应命中档位标签的纯逻辑测试。
 *
 * 现状：reactionFlash 只有三档颜色衰减，玩家看不出自己这一下是
 * 「触发反应（克制）」「打了抗性」「几乎免疫」。这里给 cue 补一行
 * 明确文字标签 —— 只消费现成的 tier 判据，不改判据本身。
 */
import { describe, it, expect } from 'vitest'
import { reactionHint } from './reactionHint'

describe('reactionHint t535 命中档位文案', () => {
  it('tier=2（克制）：反应名 + 克制，用反应强调绿', () => {
    const h = reactionHint('steam_burst', 2)
    expect(h.tag).toBe('克制')
    expect(h.text).toBe('蒸汽爆发 · 克制')
    expect(h.color).toBe('#7ee787')
  })

  it('tier=1（抗性）：次级文案用中性灰（不抢克制的主次）', () => {
    const h = reactionHint('superconduct', 1)
    expect(h.tag).toBe('抗性')
    expect(h.text).toBe('超导 · 抗性')
    expect(h.color).toBe('#8b949e')
  })

  it('tier=0（免疫）：用蓝色警示（和危机色区分开）', () => {
    const h = reactionHint('superconduct', 0)
    expect(h.tag).toBe('免疫')
    expect(h.color).toBe('#58a6ff')
  })

  it('未知反应 key 回退原文，不吞掉未知数据', () => {
    const h = reactionHint('not_a_reaction', 2)
    expect(h.text).toContain('not_a_reaction')
    expect(h.tag).toBe('克制')
  })

  it('非法 tier（NaN/越界/负数）夹到合法档位，不写 undefined 文案', () => {
    expect(reactionHint('steam_burst', Number.NaN).tag).toBe('抗性')
    expect(reactionHint('steam_burst', 99).tag).toBe('克制')
    expect(reactionHint('steam_burst', -1).tag).toBe('免疫')
  })
})
