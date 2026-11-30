// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：服务端字段类型异常时必须按权威逻辑拒绝或回退，不伪造候选/收益。
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { normalizeImpact } from './r7ImpactApply'
import { normalizeAdviceAction } from './r14AdviceAction'
import { normalizeGrowthCompare, findGrowthBaseline } from './r10GrowthCompare'
import { normalizeBattleCausal } from './r7GameplayCausal'
vi.mock('@/api/client', () => ({ request: vi.fn(), saveEquippedEquipment: vi.fn(), myBattleHistory: vi.fn(), myBattleDetail: vi.fn(), fetchMe: vi.fn() }))
beforeEach(() => vi.clearAllMocks())

const impact = { schema_version: 'rec-v1', context: 'equipment', impact: { kind: 'equipment', changes: { star_probability_estimate: null } } }
const advice = { schema_version: 'advice-action-v1', element: 'fire', based_on: ['battle#1'], kind: 'skill', candidate_id: 7, replaced_id: 3, params: { kind: 'skill', id: 7, replace: 3 }, source: 'battle' }

describe('字段类型异常时服务端权威拒绝', () => {
  it('收益 changes 非对象时拒绝，不把缺省当 null 概率', () => {
    expect(normalizeImpact({ ...impact, impact: { kind: 'equipment', changes: 'bad' } }, 'equipment')).toBeNull()
  })
  it('based_on 非数组与候选 id 非数字时拒绝', () => {
    expect(normalizeAdviceAction({ ...advice, based_on: 'bad' })).toBeNull()
    expect(normalizeAdviceAction({ ...advice, candidate_id: '7' })).toBeNull()
  })
})

describe('养成对比入参为空或时间戳无效时诚实空态', () => {
  it('列表为 null 不给差值也不给基线', () => {
    const view = normalizeGrowthCompare(null as never)
    expect(view.available).toBe(false)
    expect(view.rows).toEqual([])
    expect(findGrowthBaseline(null as never, 4)).toBeNull()
  })
  it('创建时间戳为 null 的结算不算真实凭据', () => {
    const view = normalizeGrowthCompare([
      { level_id: 4, replay_hash: 'h1', created_at: null, score: 10 },
      { level_id: 4, replay_hash: 'h2', created_at: 2000, score: 20 },
    ] as never)
    expect(view.available).toBe(false)
  })
})

describe('战报细分字段为 null 时不编造元素名', () => {
  it('元素与反应显式 null 都回退到未细分文案', () => {
    const v = normalizeBattleCausal({ id: 1, score: 0, stars: 0, leaked: 0, reactions: 0, elements_used: null, reactions_used: null } as never)
    expect(v.topElements).toEqual([])
    expect(v.topReactions).toEqual([])
    expect(v.text).toContain('出战元素（战报未细分）')
    expect(v.text).toContain('战报未细分')
  })
})
