// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：战斗反馈归因的边界分支（缺数据、无效编码、多元素、多种失败原因）。
import { describe, it, expect } from 'vitest'
import {
  summarizeCardPicks, damageShareFromEvents, reactionCue, reactionLearningAdvice, defeatReview,
} from './feedback'

describe('feedback 边界分支', () => {
  it('card_picks 忽略非整数与越界编码，跳过码与弃零码不重复计数', () => {
    const s = summarizeCardPicks([1.5, Number.NaN, -2, -23, -6, -3, -1])
    expect(s.total).toBe(7)
    expect(s.taken).toBe(1)      // -3 → 取原手牌第 0 张；1.5/NaN/-2/-23 无效
    expect(s.skipped).toBe(1)    // 只有 -1 是跳过；-6 是弃 0 张的合法码
    expect(s.discarded).toBe(0)
  })

  it('伤害占比只认正数，非法金额与非 hit/reaction 类型不入账', () => {
    const share = damageShareFromEvents([
      { type: 'hit', damage: 0 },
      { type: 'hit', damage: -5 },
      { type: 'hit', damage: Number.NaN },
      { type: 'reaction', damage: Number.NaN },
      { type: 'skill', damage: 100 },
      { type: 'hit', damage: 3 },
      { type: 'reaction', damage: 1 },
    ])
    expect(share.totalDamage).toBe(3)
    expect(share.reactionDamage).toBe(1)
    expect(share.ratioPct).toBe(33.3)
    expect(damageShareFromEvents([{ type: 'reaction', damage: 5 }]).ratioPct).toBeNull()
  })

  it('未知反应键与缺元素时给出诚实空态，不编造机制', () => {
    const unknown = reactionCue('not_a_reaction' as never, 'fire', 'ice', 1n)
    expect(unknown.name).toBe('not_a_reaction')
    expect(unknown.pair).toBe('焰+冰')
    expect(unknown.cue).toContain('焰+冰触发not_a_reaction，反应详情未上报')
    expect(unknown.cue).not.toContain('元素组合未上报，')
    const missing = reactionCue('burn_cloud', undefined, '', 0)
    expect(missing.pair).toBe('元素组合未上报')
    expect(missing.cue).toContain('元素组合未上报，燃烧云详情无法归因')
  })

  it('反应建议过滤无效计数/未知键，缺元素时不强行解锁', () => {
    const none = reactionLearningAdvice({
      reactionsUsed: { overheat: Number.NaN, bogus: 9, steam_burst: 0 },
      elementsUsed: null,
    })
    expect(none).toContain('未上报反应使用记录')
    const single = reactionLearningAdvice({
      reactionsUsed: { steam_burst: 2 },
      elementsUsed: { fire: 1, unknown_el: 5 },
    })
    expect(single).toContain('焰+冰触发蒸汽爆发 ×2')
    expect(single).toContain('下一局补 电（已有 焰）')
    const armor = reactionLearningAdvice({
      reactionsUsed: { armor_break: 3 },
      elementsUsed: {},
    })
    expect(armor).toContain('焰+动能触发破甲击退 ×3')
    const covered = reactionLearningAdvice({
      reactionsUsed: { steam_burst: 1, overheat: 1, burn_cloud: 1, superconduct: 1, flash_freeze: 1, corrosion_spread: 1, armor_break: 1 },
      elementsUsed: { fire: 1, ice: 1, lightning: 1, corrosion: 1, kinetic: 1 },
    })
    expect(covered).toContain('当前元素已覆盖本局已触发反应')
  })

  it('失败复盘覆盖多种失败原因与缺字段分支', () => {
    const noReactions = defeatReview({ wave: null, kills: 10, leaked: 2, reactions: 0 })
    expect(noReactions).toContain('失守波次未上报')
    expect(noReactions).toContain('反应 0 次')
    expect(noReactions).toContain('反应链未触发')
    expect(noReactions).not.toContain('本局缺少失败复盘')

    const skipped = defeatReview({ wave: 3, kills: 5, leaked: 4, reactions: 2, cardPicks: [-1, -1, 0] })
    expect(skipped).toContain('跳过选卡 2 波')
    expect(skipped).toContain('多次跳过选卡')

    const multi = defeatReview({ wave: 3, kills: 5, leaked: 4, reactions: 2, elementsUsed: { fire: 1, ice: 2 } })
    expect(multi).toContain('元素 焰、冰（2 种）')
    expect(multi).toContain('防线压力高于本局构筑承受力')

    const noPicks = defeatReview({ wave: 1, kills: null, leaked: null, reactions: null, cardPicks: [] })
    expect(noPicks).toContain('本局无选卡记录')
    expect(noPicks).toContain('漏怪 未上报，击杀 未上报')

    const oneSkip = defeatReview({ wave: 1, kills: 1, leaked: 1, reactions: 1, cardPicks: [-1] })
    expect(oneSkip).toContain('下一局不要连续跳过选卡')
  })
})
