// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：R7/R10/R12 派生视图只消费服务端权威字段，缺字段诚实空态。
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { normalizeBattleCausal, fetchLatestBattleCausal } from './r7GameplayCausal'
import { normalizeGemGain, r10GemGainCacheKey, captureGemGain } from './r10GemGain'
import { computeGrowthPriority, resolveR12Cta } from './r12GrowthPriority'

const history = vi.hoisted(() => vi.fn())
const detail = vi.hoisted(() => vi.fn())
const fetchMe = vi.hoisted(() => vi.fn())
vi.mock('@/api/client', () => ({ myBattleHistory: history, myBattleDetail: detail, fetchMe }))
beforeEach(() => vi.clearAllMocks())

describe('normalizeBattleCausal（战报因果只认真实字段）', () => {
  it('没有战报时零值空态', () => {
    const v = normalizeBattleCausal(null)
    expect(v.hasHistory).toBe(false)
    expect(v.topElements).toEqual([])
    expect(v.text).toContain('没有战报')
  })

  it('元素/反应计数只取正有限值，未知键逐字保留，最多三项', () => {
    const v = normalizeBattleCausal({
      id: 9, score: 12, stars: 3, leaked: 1, reactions: 4, replay_hash: 'abcdef123',
      elements_used: { fire: 5, ice: 3, lightning: 2, corrosion: 1, kinetic: 0, bogus: -1 },
      reactions_used: { 'fire+ice': 3, steam_burst: 1, bogus: 'x' },
    } as never)
    expect(v.hasHistory).toBe(true)
    expect(v.topElements.map((x) => x.name)).toEqual(['焰', '冰', '电'])
    expect(v.topReactions.map((x) => x.name)).toEqual(['焰+冰', 'steam_burst'])
    expect(v.text).toContain('焰 5 次')
    expect(v.source).toContain('abcdef12')
  })

  it('战报缺细分字段时不编造元素名', () => {
    const v = normalizeBattleCausal({ id: 1, score: 0, stars: 0, leaked: 0, reactions: 0 } as never)
    expect(v.text).toContain('出战元素（战报未细分）')
    expect(v.text).toContain('战报未细分')
  })

  it('取最近战报：无历史/请求失败都回空态', async () => {
    history.mockResolvedValueOnce({ items: [] })
    expect((await fetchLatestBattleCausal()).hasHistory).toBe(false)
    history.mockRejectedValueOnce(new Error('down'))
    expect((await fetchLatestBattleCausal()).hasHistory).toBe(false)
    history.mockResolvedValueOnce({ items: [{ id: 7 }] })
    detail.mockResolvedValueOnce({ id: 7, score: 5 } as never)
    expect((await fetchLatestBattleCausal()).score).toBe(5)
  })
})

describe('normalizeGemGain（佩戴差分只认权威快照）', () => {
  const snap = (attack: number, extra: Record<string, number> = {}) => ({ user_id: 1, build: { attacker: { attack, ...extra } } })

  it('缺快照/攻击非数字/用户不一致都不给收益', () => {
    expect(normalizeGemGain(null).available).toBe(false)
    expect(normalizeGemGain({ before: snap('3' as never), after: snap(4) }).available).toBe(false)
    expect(normalizeGemGain({ before: snap(3), after: { ...snap(4), user_id: 2 } }).available).toBe(false)
  })

  it('合法快照只差分双方都有数字的字段', () => {
    const v = normalizeGemGain({ before: snap(3, { crit_permille: 10 }), after: snap(5, { crit_permille: 12, armor_permille: 9 }) })
    expect(v.available).toBe(true)
    expect(v.rows).toEqual([
      { key: 'attack', label: '攻击', before: 3, after: 5, delta: 2 },
      { key: 'crit_permille', label: '暴击率‰', before: 10, after: 12, delta: 2 },
    ])
    expect(r10GemGainCacheKey(1, 7)).toBe('lyp:r10:gem-gain:1:7')
  })

  it('采集 /me 失败时返回 null，不伪造 after 快照', async () => {
    fetchMe.mockRejectedValueOnce(new Error('down'))
    expect(await captureGemGain({})).toBeNull()
    fetchMe.mockResolvedValueOnce({ user_id: 1 })
    expect(await captureGemGain('before')).toEqual({ before: 'before', after: { user_id: 1 } })
  })
})

describe('computeGrowthPriority（跨页同一短板口径）', () => {
  it('无评分/权重全 0/全部补满时诚实空态', () => {
    expect(computeGrowthPriority(null, {})).toBeNull()
    expect(computeGrowthPriority({ element_coverage: 1 }, { element_coverage: 0 })).toBeNull()
    const full = { element_coverage: 5, reaction_coverage: 7, mastery_done: 8, equipment_synergy: 18, mechanic_depth: 8 }
    expect(computeGrowthPriority(full, { element_coverage: 1 })).toBeNull()
  })

  it('权重份额 × 缺口选最大短板，自指路由避免 navigateTo 死循环', () => {
    const priority = computeGrowthPriority(
      { element_coverage: 0, reaction_coverage: 0 },
      { element_coverage: 1, reaction_coverage: 2 },
    )!
    expect(priority.label).toBe('反应链')
    expect(priority.value).toBe('0/7')
    expect(priority.hint).toBe('/pages/reactions/reactions')
    expect(resolveR12Cta(priority, '/pages/reactions/reactions')).toEqual({ self: true, label: '在本页强化反应链' })
    expect(resolveR12Cta(priority, '/pages/equipment/equipment')).toEqual({ self: false, label: '看反应搭配' })
    expect(resolveR12Cta(null, '/x')).toEqual({ self: false, label: '' })
  })
})
