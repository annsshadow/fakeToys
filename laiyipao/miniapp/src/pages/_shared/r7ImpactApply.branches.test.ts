// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：收益只能来自服务端，星级概率绝不本地估。
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { normalizeImpact, normalizeImpactCard, applyEquipmentImpact } from './r7ImpactApply'

const saveEquipped = vi.hoisted(() => vi.fn(async (_ids: number[]) => true))
vi.mock('@/api/client', () => ({ request: vi.fn(), saveEquippedEquipment: saveEquipped }))

const payload = {
  schema_version: 'rec-v1',
  context: 'equipment',
  generated_at: '2026-11-01T00:00:00Z',
  input_snapshot: { config_version: '/config@7', battle_count: 12, window_days: 7 },
  insights: [{ basis: ['battle#1', '/config@7'] }],
  evidence: [{ metric: '伤害', value: '120', source: 'server' }],
  impact: {
    kind: 'equipment', candidate_id: 7, replaced_id: 3,
    candidate_name: '新甲', replaced_name: '旧甲',
    baseline: { attack_permille: 100, armor_permille: 200, estimated_damage_per_wave: 500, power: 1000, rating_total: 80 },
    candidate: { attack_permille: 110, armor_permille: 220, estimated_damage_per_wave: 550, power: 1100, rating_total: 85 },
    changes: {
      attack_permille_delta: 10, armor_permille_delta: 20, damage_per_wave_delta: 50,
      damage_per_wave_pct: 10, power_delta: 100, rating_total_delta: 5,
      star_rate_observed: 0.7, star_probability_estimate: null,
    },
  },
}

beforeEach(() => vi.clearAllMocks())

describe('normalizeImpact（收益只能来自服务端）', () => {
  it('拒绝错版本、错上下文、空码与非对象 impact', () => {
    expect(normalizeImpact(null, 'equipment')).toBeNull()
    expect(normalizeImpact({ ...payload, schema_version: 'x' }, 'equipment')).toBeNull()
    expect(normalizeImpact({ ...payload, context: 'skill' }, 'equipment')).toBeNull()
    expect(normalizeImpact({ ...payload, empty_reason: { code: 'NO_HISTORY' } }, 'equipment')).toBeNull()
    expect(normalizeImpact({ ...payload, impact: 'x' }, 'equipment')).toBeNull()
    expect(normalizeImpact({ ...payload, impact: { ...payload.impact, kind: 'skill' } }, 'equipment')).toBeNull()
    expect(normalizeImpact({ ...payload, impact: { ...payload.impact, changes: { star_probability_estimate: 0.9 } } }, 'equipment')).toBeNull()
  })

  it('归一合法收益：字段来自响应且星级概率为 null', () => {
    const v = normalizeImpact(payload, 'equipment')!
    expect(v.candidateId).toBe(7)
    expect(v.changes.starRateObserved).toBe(0.7)
    expect(v.changes.starProbabilityEstimate).toBeNull()
    expect(v.basis).toEqual(['battle#1', '/config@7'])
    expect(v.configVersion).toBe('/config@7')
    expect(v.evidence[0].source).toBe('server')
  })

  it('空码映射为诚实空态卡', () => {
    expect(normalizeImpactCard({ ...payload, empty_reason: { code: 'NO_HISTORY', message: '暂无历史' } }, 'equipment')).not.toBeNull()
    expect(normalizeImpactCard(null, 'equipment')).toBeNull()
  })
})

describe('applyEquipmentImpact（确认后整组替换）', () => {
  it('摘掉旧件与同槽旧件，保证候选只出现一次', () => {
    applyEquipmentImpact([
      { id: 3, slot: 'armor', equipped: true },
      { id: 9, slot: 'armor', equipped: true },
      { id: 5, slot: 'weapon', equipped: true },
      { id: 6, slot: 'ring', equipped: false },
    ], 7, 3, 'armor')
    expect(saveEquipped).toHaveBeenCalledWith([5, 7])
  })
})
