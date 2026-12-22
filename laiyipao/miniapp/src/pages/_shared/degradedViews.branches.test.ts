// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：服务端响应降级与请求失败时，推荐/收益写入必须诚实回退，绝不伪造数字。
import { describe, expect, it, vi, beforeEach } from 'vitest'
import {
  normalizeImpact, normalizeImpactCard, fetchRecommendationImpact, applyEquipmentImpact,
} from './r7ImpactApply'
import { fetchAdviceAction, normalizeAdviceAction, applyAdviceAction, type R14ApplyStore } from './r14AdviceAction'
import { normalizeRecommendation } from './r6Recommendation'
import { normalizeGrowthCompare } from './r10GrowthCompare'
import { request } from '@/api/client'

const saveEquipped = vi.hoisted(() => vi.fn(async (_ids: number[]) => true))
vi.mock('@/api/client', () => ({ request: vi.fn(), saveEquippedEquipment: saveEquipped }))

beforeEach(() => vi.clearAllMocks())

const impactPayload = {
  schema_version: 'rec-v1',
  context: 'equipment',
  impact: {
    kind: 'equipment',
    changes: { star_probability_estimate: null },
  },
}

const advicePayload = {
  schema_version: 'advice-action-v1',
  element: 'fire',
  based_on: ['battle#1'],
  kind: 'skill',
  candidate_id: 7,
  replaced_id: 3,
  params: { kind: 'skill', id: 7, replace: 3 },
  source: 'battle',
}

function store(over: Partial<R14ApplyStore> = {}): R14ApplyStore {
  return {
    loadout: [3, 1, 2, 0],
    equipment: [],
    loadLoadout: vi.fn(async () => {}),
    persistLoadout: vi.fn(async () => true),
    loadEquipment: vi.fn(async () => {}),
    ...over,
  }
}

describe('R7 收益：降级响应不伪造字段', () => {
  it('快照、洞察、证据缺失时逐字回退到诚实缺省值', () => {
    const v = normalizeImpact({
      ...impactPayload,
      input_snapshot: 'bad',
      insights: 'bad',
      evidence: 'bad',
      generated_at: 7,
    }, 'equipment')!
    expect(v.candidateId).toBe(0)
    expect(v.baseline.attackPermille).toBe(0)
    expect(v.candidate.power).toBe(0)
    expect(v.changes.starRateObserved).toBeNull()
    expect(v.basis).toEqual([])
    expect(v.evidence).toEqual([])
    expect(v.configVersion).toBe('未标注')
    expect(v.generatedAt).toBe('')
  })

  it('证据数组里的非对象与非法值被过滤或逐字降级', () => {
    const v = normalizeImpact({
      ...impactPayload,
      insights: [null, 7, { basis: 'bad' }],
      evidence: [null, 'x', { metric: 7, value: {}, source: 42, unit: 9, window: false }],
    }, 'equipment')!
    expect(v.basis).toEqual([])
    expect(v.evidence).toEqual([{
      metric: '指标', value: '—', unit: '', source: 'unknown', window: '—',
    }])
  })

  it('空原因不是对象时不给空卡；合法空码带数值消息时仍回诚实空态', () => {
    expect(normalizeImpactCard({ ...impactPayload, empty_reason: 'bad' }, 'equipment')).toBeNull()
    const card = normalizeImpactCard({
      schema_version: 'rec-v1',
      empty_reason: { code: 'NO_HISTORY', message: 42 },
    }, 'equipment')!
    expect(card.status).toBe('empty')
    expect(card.basis[0]).toContain('还没有可参照的战斗历史')
  })

  it('请求成功/失败都只返回真实收益或明确错误', async () => {
    vi.mocked(request).mockResolvedValueOnce(impactPayload)
    const ok = await fetchRecommendationImpact('equipment', 7, 3)
    expect(ok.error).toBe('')
    expect(ok.impact?.candidateId).toBe(0)
    expect(ok.card).toBeNull()

    vi.mocked(request).mockRejectedValueOnce(new Error('网络断开'))
    expect((await fetchRecommendationImpact('equipment', 7, 3)).error).toBe('网络断开')
    vi.mocked(request).mockRejectedValueOnce('bad')
    expect((await fetchRecommendationImpact('equipment', 7, 3)).error).toBe('真实收益预估请求失败')
  })

  it('候选已在整组替换结果中时不重复追加', () => {
    applyEquipmentImpact([
      { id: 7, slot: 'armor', equipped: true },
      { id: 3, slot: 'weapon', equipped: true },
    ], 7, 3, 'weapon')
    expect(saveEquipped).toHaveBeenCalledWith([7])
  })
})

describe('R14 权威动作：降级响应与写入失败', () => {
  it('带 reaction 的查询走白名单编码；请求失败返回 null', async () => {
    vi.mocked(request).mockResolvedValueOnce(advicePayload)
    const action = await fetchAdviceAction({ element: 'fire', source: 'battle', reaction: 'fire+ice' })
    expect(action?.status).toBe('ready')
    expect(String(vi.mocked(request).mock.calls[0]?.[0])).toContain('reaction=fire%2Bice')
    vi.mocked(request).mockRejectedValueOnce(new Error('down'))
    expect(await fetchAdviceAction({ element: 'fire', source: 'battle' })).toBeNull()
  })

  it('证据字段类型不对时按权威逻辑逐字降级，不吞掉合法候选', () => {
    const action = normalizeAdviceAction({
      ...advicePayload,
      based_on: [7, 'battle#1'],
      evidence: [{ metric: 7, value: {}, source: 42, unit: 9, window: false }],
    })!
    expect(action.status).toBe('ready')
    expect(action.evidence[0]).toEqual({
      metric: '指标', value: '—', unit: '', source: 'unknown', window: '—',
    })
  })

  it('出战槽为空时补齐四个槽并诚实拒绝；读配置抛错时原配置不变', async () => {
    const ready = normalizeAdviceAction(advicePayload)!
    const missingSlot = await applyAdviceAction(ready, store({ loadout: [] }))
    expect(missingSlot.ok).toBe(false)
    expect(missingSlot.error).toContain('槽位已变化')
    const failed = await applyAdviceAction(ready, store({
      loadLoadout: vi.fn(async () => { throw new Error('读配置失败') }),
    }))
    expect(failed.ok).toBe(false)
    expect(failed.error).toContain('读配置失败')
  })
})

describe('R6/R10 降级字段', () => {
  const rec = {
    schema_version: 'rec-v1',
    context: 'skills',
    model: { name: 'rules', version: 'rec-v1' },
    insights: [{ headline: '推荐', confidence: null, cta: { route: '/subPackages/extra/pages/skills/skills' } }],
  }
  it('洞察、参数、证据、依据字段类型不对时逐字回退', () => {
    const card = normalizeRecommendation({
      ...rec,
      insights: 'bad',
    }, 'skills')
    expect(card).toBeNull()
    const card2 = normalizeRecommendation({
      ...rec,
      insights: [{ ...rec.insights[0], cta: { route: '/subPackages/extra/pages/skills/skills', params: 'bad' }, basis: 'bad' }],
      evidence: 'bad',
    }, 'skills')!
    expect(card2.cta.params).toEqual({})
    expect(card2.evidence).toEqual([])
    // 依据缺省时按 r6 权威逻辑回退到一句诚实说明，不伪造来源
    expect(card2.basis).toEqual(['依据来自推荐接口 evidence[] 与输入快照'])
  })

  it('数值时间戳按服务端原值排序并差分', () => {
    // FIELDS 只认 number：字符串分数不算真实字段，不进差值，避免伪造证据。
    const view = normalizeGrowthCompare([
      { level_id: 4, replay_hash: 'h1', created_at: 1000, score: 10 },
      { level_id: 4, replay_hash: 'h2', created_at: 2000, score: 20 },
    ] as never)
    expect(view.available).toBe(true)
    expect(view.rows.find((r) => r.label === '分数')).toEqual({ label: '分数', before: 10, after: 20, delta: 10 })
  })
})
