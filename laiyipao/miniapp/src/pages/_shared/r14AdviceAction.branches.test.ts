// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// 真实业务测试：R14 服务端权威 CTA 归一与写入，覆盖防作弊拒绝分支。
import { describe, expect, it, vi, beforeEach } from 'vitest'
import { normalizeAdviceAction, applyAdviceAction, type R14ApplyStore } from './r14AdviceAction'

const saveEquipped = vi.hoisted(() => vi.fn(async (_ids: number[]) => true))
vi.mock('@/api/client', () => ({
  request: vi.fn(),
  saveEquippedEquipment: saveEquipped,
}))

const base = {
  schema_version: 'advice-action-v1',
  element: 'fire',
  based_on: ['battle#42', '/config@7'],
  badge: 'AI',
  evidence: [{ metric: '伤害', value: 120, unit: '', source: '', window: '' }],
  params: { kind: 'skill', id: 7, replace: 3 },
  kind: 'skill',
  candidate_id: 7,
  replaced_id: 3,
  candidate_name: '烈焰强化',
  replaced_name: '旧火球',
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

beforeEach(() => vi.clearAllMocks())

describe('normalizeAdviceAction（R14 服务端权威）', () => {
  it('拒绝非对象、错版本、错来源与非对象证据', () => {
    expect(normalizeAdviceAction(null)).toBeNull()
    expect(normalizeAdviceAction({ ...base, schema_version: 'wrong' })).toBeNull()
    expect(normalizeAdviceAction(base, 'reactions')).toBeNull()
    expect(normalizeAdviceAction({ ...base, source: 'reactions' }, 'battle')).toBeNull()
    // 证据非数组时按服务端逻辑回退为空数组，不吞掉合法候选
    const noEvidence = normalizeAdviceAction({ ...base, evidence: 'x' })
    expect(noEvidence).not.toBeNull()
    expect(noEvidence!.evidence).toEqual([])
  })

  it('拒绝空元素与空依据', () => {
    expect(normalizeAdviceAction({ ...base, element: '' })).toBeNull()
    expect(normalizeAdviceAction({ ...base, based_on: [] })).toBeNull()
  })

  it('接受合法技能候选并归一证据', () => {
    const a = normalizeAdviceAction(base)
    expect(a).not.toBeNull()
    expect(a!.status).toBe('ready')
    expect(a!.params).toEqual({ kind: 'skill', id: 7, replace: 3 })
    expect(a!.evidence[0].source).toBe('')
    // str 仅对非字符串回退 unknown，空字符串按服务端原值保留
    expect(normalizeAdviceAction({ ...base, evidence: [{ metric: '伤害', value: 120, source: 42 }] })!.evidence[0].source).toBe('unknown')
  })

  it('空态：合法 code 零 id 可过，携带写参数必须拒绝', () => {
    const empty = { ...base, candidate_id: 0, replaced_id: 0, params: null, empty_reason: { code: 'NO_HISTORY' } }
    expect(normalizeAdviceAction(empty)!.status).toBe('empty')
    expect(normalizeAdviceAction({ ...empty, candidate_id: 5 })).toBeNull()
    expect(normalizeAdviceAction({ ...empty, params: base.params })).toBeNull()
    expect(normalizeAdviceAction({ ...empty, empty_reason: { code: 'BOGUS' } })).toBeNull()
  })

  it('拒绝非法 kind、id、params 不一致与非法预览路由', () => {
    expect(normalizeAdviceAction({ ...base, kind: 'other' })).toBeNull()
    expect(normalizeAdviceAction({ ...base, candidate_id: 0 })).toBeNull()
    expect(normalizeAdviceAction({ ...base, candidate_id: 3 })).toBeNull()
    expect(normalizeAdviceAction({ ...base, params: { kind: 'equipment', id: 7, replace: 3 } })).toBeNull()
    expect(normalizeAdviceAction({ ...base, preview_route: 'http://evil' })).toBeNull()
  })
})

describe('applyAdviceAction（只写服务端权威候选）', () => {
  const action = normalizeAdviceAction(base)!

  it('非 ready 状态不写入', async () => {
    const s = store()
    const empty = normalizeAdviceAction({ ...base, candidate_id: 0, replaced_id: 0, params: null, empty_reason: { code: 'NO_HISTORY' } })!
    expect((await applyAdviceAction(empty, s)).ok).toBe(false)
    expect(s.persistLoadout).not.toHaveBeenCalled()
  })

  it('技能：槽位变化/候选已装/写入失败各自拒绝', async () => {
    expect((await applyAdviceAction(action, store({ loadout: [1, 2, 0, 0] }))).ok).toBe(false)
    expect((await applyAdviceAction(action, store({ loadout: [7, 2, 0, 0] }))).ok).toBe(false)
    expect((await applyAdviceAction(action, store({ persistLoadout: vi.fn(async () => false) }))).ok).toBe(false)
  })

  it('技能：成功后写入候选 id 并返回候选名', async () => {
    const s = store()
    expect(await applyAdviceAction(action, s)).toEqual({ ok: true, error: '', doneName: '烈焰强化' })
    expect(s.persistLoadout).toHaveBeenCalledWith([7, 1, 2, 0])
  })

  it('装备：未拥有候选/写入异常各自失败，合法候选整组替换', async () => {
    const eq = normalizeAdviceAction({ ...base, kind: 'equipment', params: { kind: 'equipment', id: 7, replace: 3 } })!
    expect((await applyAdviceAction(eq, store())).ok).toBe(false)
    const boom = store({ equipment: [{ id: 7, slot: 'armor', equipped: false }], loadEquipment: vi.fn(async () => { throw new Error('db down') }) })
    expect((await applyAdviceAction(eq, boom)).ok).toBe(false)
    const ok = store({ equipment: [{ id: 7, slot: 'armor', equipped: false }, { id: 3, slot: 'armor', equipped: true }] })
    expect((await applyAdviceAction(eq, ok)).ok).toBe(true)
    expect(saveEquipped).toHaveBeenCalled()
  })
})
