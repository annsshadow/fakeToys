// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：R6 推荐卡与 R10 养成差值的拒绝/兜底分支，校验服务端字段权威。
import { describe, it, expect } from 'vitest'
import { normalizeRecommendation, emptyRecommendation, localFallbackCard } from './r6Recommendation'
import { normalizeGrowthCompare, findGrowthBaseline } from './r10GrowthCompare'

const rec = {
  schema_version: 'rec-v1',
  context: 'skills',
  model: { name: 'rules', version: 'rec-v1' },
  insights: [{
    headline: '推荐升级', confidence: null,
    basis: ['battle#1', '', 42],
    cta: { label: '去看看', route: '/subPackages/extra/pages/skills/skills', params: { id: 7, name: 'x', bad: {} } },
  }],
  evidence: [
    { metric: '伤害', value: 12, source: 'server' },
    { metric: 9, value: { bad: true }, source: 42 },
  ],
  input_snapshot: { window_days: 7, battle_count: 3, config_version: '/config@1' },
  generated_at: '2026-11-01T00:00:00Z',
}

describe('R6 推荐卡归一分支', () => {
  it('拒绝错版本/错上下文/缺模型/坏洞察/非法置信度', () => {
    expect(normalizeRecommendation(null, 'skills')).toBeNull()
    expect(normalizeRecommendation({ ...rec, schema_version: 'x' }, 'skills')).toBeNull()
    expect(normalizeRecommendation({ ...rec, context: 'equipment' }, 'skills')).toBeNull()
    expect(normalizeRecommendation({ ...rec, model: null }, 'skills')).toBeNull()
    expect(normalizeRecommendation({ ...rec, model: { name: 7, version: 'v' } }, 'skills')).toBeNull()
    expect(normalizeRecommendation({ ...rec, insights: [] }, 'skills')).toBeNull()
    expect(normalizeRecommendation({ ...rec, insights: [{ headline: 3, cta: { route: 'x' } }] }, 'skills')).toBeNull()
    expect(normalizeRecommendation({ ...rec, insights: [{ ...rec.insights[0], confidence: 'high' }] }, 'skills')).toBeNull()
  })

  it('合法响应：模型名归一、参数白名单、证据与统计窗口都来自服务端', () => {
    const card = normalizeRecommendation(rec, 'skills')!
    expect(card.engineLabel).toBe('规则引擎 · rules rec-v1')
    expect(card.cta.params).toEqual({ id: 7, name: 'x' })
    expect(card.evidence).toEqual([
      { metric: '伤害', value: 12, unit: '', source: 'server', window: '—' },
      { metric: '指标', value: '—', unit: '', source: 'unknown', window: '—' },
    ])
    expect(card.basis).toEqual(['battle#1', '统计窗口 7 天 / 3 场', '配置版本 /config@1'])
    expect(card.generatedAt).toBe('2026-11-01T00:00:00Z')

    const stats = normalizeRecommendation({ ...rec, model: { name: 'stats', version: 'v2' } }, 'skills')!
    expect(stats.engineLabel).toBe('统计模型 · stats v2')
    const gpt = normalizeRecommendation({ ...rec, model: { name: 'GPT-4', version: 'x' } }, 'skills')!
    expect(gpt.engineLabel).toBe('规则引擎 · rules x')
    const override = normalizeRecommendation({ ...rec, insights: [{ ...rec.insights[0], model: { kind: 'statistical', name: 'm', version: '9' } }] }, 'skills')!
    expect(override.engineLabel).toBe('统计模型 · rules 9')
  })

  it('快照与依据缺省、空态消息与本地兜底都诚实', () => {
    const bare = normalizeRecommendation({
      ...rec, input_snapshot: null,
      insights: [{ ...rec.insights[0], basis: [] }],
      generated_at: 42,
    }, 'skills')!
    expect(bare.basis).toEqual(['依据来自推荐接口 evidence[] 与输入快照'])
    expect(bare.generatedAt).toBeUndefined()
    const partial = normalizeRecommendation({ ...rec, input_snapshot: { window_days: 7 } }, 'skills')!
    expect(partial.basis).toContain('统计窗口 7 天')
    expect(partial.basis).not.toContain('配置版本 /config@1')
    const configOnly = normalizeRecommendation({ ...rec, input_snapshot: { config_version: '/config@2' } }, 'skills')!
    expect(configOnly.basis).toContain('配置版本 /config@2')

    const empty = normalizeRecommendation({ ...rec, empty_reason: { code: 'NO_HISTORY' } }, 'skills')!
    expect(empty.status).toBe('empty')
    expect(empty.emptyCode).toBe('NO_HISTORY')
    expect(empty.basis[0]).toContain('还没有可参照的战斗历史')
    expect(emptyRecommendation('CONFIG_MISSING', '自定义原因').basis[0]).toContain('自定义原因')
    expect(emptyRecommendation('UNKNOWN').basis[0]).toContain('推荐所需数据尚未就绪')
    const local = localFallbackCard({ context: 'skills', headline: 'h', basis: [], ctaLabel: 'l', ctaRoute: 'r' })
    expect(local.status).toBe('local')
    expect(local.engineLabel).toContain('本地规则引擎')
  })
})

describe('R10 养成差值分支', () => {
  const battle = (over: Record<string, unknown> = {}) => ({
    level_id: 4, replay_hash: 'h' + String(over.id ?? ''), created_at: '2026-11-01T00:00:00Z',
    score: 10, stars: 1, ...over,
  }) as any

  it('数据不足/无同关配对时不给差值', () => {
    expect(normalizeGrowthCompare([]).available).toBe(false)
    expect(normalizeGrowthCompare([battle({ id: 1 })]).available).toBe(false)
    expect(normalizeGrowthCompare([battle({ id: 1, level_id: 1 }), battle({ id: 2, level_id: 2 })]).available).toBe(false)
    expect(normalizeGrowthCompare([battle({ id: 1, created_at: 'bad' }), battle({ id: 2 })]).available).toBe(false)
  })

  it('同关两次真实结算给可信差值，数字字段优先服务端值', () => {
    const view = normalizeGrowthCompare([
      battle({ id: 1, created_at: '2026-10-30T00:00:00Z', score: 100, kills: 5 }),
      battle({ id: 2, created_at: '2026-11-01T00:00:00Z', score: 120, kills: 8 }),
    ])
    expect(view.available).toBe(true)
    expect(view.levelId).toBe(4)
    expect(view.hashes).toEqual(['h1', 'h2'])
    expect(view.rows.find((r) => r.label === '分数')).toEqual({ label: '分数', before: 100, after: 120, delta: 20 })
    expect(view.rows.find((r) => r.label === '击杀')).toEqual({ label: '击杀', before: 5, after: 8, delta: 3 })
    expect(view.basis).toContain('h1 / h2')
  })

  it('基线只取同关最近一次带哈希的结算', () => {
    expect(findGrowthBaseline([], 4)).toBeNull()
    const list = [
      battle({ id: 1, created_at: 1000 }),
      battle({ id: 2, created_at: 3000 }),
      battle({ id: 3, created_at: 2000, level_id: 9 }),
      battle({ id: 4, created_at: 'bad' }),
    ]
    expect(findGrowthBaseline(list, 4)?.replay_hash).toBe('h2')
    expect(findGrowthBaseline(list, 5)).toBeNull()
  })
})
