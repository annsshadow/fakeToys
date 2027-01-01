// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * #600/#601/#602：管理端防线推荐卡片。
 * - #600 本地推荐文案称「败场最多」，必须按 losses 降序选人，而不是净负场；
 * - #601 过期/恰好到期的护盾与空护盾一样计入「无护盾」；
 * - #602 旧一轮推荐请求晚成功/晚失败不得覆盖或清空最新卡片。
 */
import { flushPromises, mount } from '@vue/test-utils'
import ElementPlus from 'element-plus'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { buildLocalRecommendation, isShieldActive } from '@/utils/recommendation'

const fetchDefenses = vi.hoisted(() => vi.fn())
const fetchAdminRecommendation = vi.hoisted(() => vi.fn())

vi.mock('@/api', () => ({
  fetchDefenses,
  fetchAdminDefenseChallenges: vi.fn(),
  exportDefenseChallengesCsv: vi.fn(),
  deleteDefense: vi.fn(),
}))
vi.mock('@/utils/recommendation', async (importOriginal) => {
  const mod = await importOriginal<typeof import('@/utils/recommendation')>()
  return { ...mod, fetchAdminRecommendation }
})

import DefensesView from '@/views/DefensesView.vue'

type Row = Record<string, unknown>
function row(name: string, wins: number, losses: number, shielded_until = ''): Row {
  return { id: 1, owner_id: 9, owner_name: '玩家', name, power: 1, element_coverage: 1, mastery_done: 0, wins, losses, shielded_until, snapshot_hash: 'h', updated_at: '2026-01-01T00:00:00Z' }
}
function recResp(headline: string) {
  return {
    schema_version: '1',
    generated_at: '2026-12-31T00:00:00Z',
    context: 'defenses',
    evidence: [],
    insights: [{ id: 'i1', headline, basis: ['依据'], cta: { label: '查看', route: '/admin/defenses' }, confidence: 'rule_based', model: { name: 'rule', version: '1' } }],
  }
}
function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => { resolve = res; reject = rej })
  return { promise, resolve, reject }
}
function refreshButton(wrapper: ReturnType<typeof mount>) {
  const btn = wrapper.findAll('button').find((b) => b.text() === '刷新')
  expect(btn, '找不到刷新按钮').toBeTruthy()
  return btn!
}

beforeEach(() => {
  vi.clearAllMocks()
})
afterEach(() => {
  vi.useRealTimers()
})

describe('#600 本地推荐按败场总数降序且文案数值一致', () => {
  it('A 20 胜 10 负 vs B 0 胜 3 负：推荐败场最多的 A，而不是净负场更高的 B', () => {
    const out = buildLocalRecommendation('defenses', {
      rows: [row('A', 20, 10), row('B', 0, 3)],
    })
    expect(out.headline).toContain('防线「A」')
    expect(out.headline).toContain('败场 10 最多')
  })

  it('并列取先出现者、全零也不崩，且推荐对象 losses 等于列表最大值', () => {
    const tie = buildLocalRecommendation('defenses', { rows: [row('甲', 0, 5), row('乙', 10, 5)] })
    expect(tie.headline).toContain('防线「甲」')
    expect(tie.headline).toContain('败场 5 最多')
    const zero = buildLocalRecommendation('defenses', { rows: [row('丙', 0, 0), row('丁', 0, 0)] })
    expect(zero.headline).toContain('防线「丙」')
    expect(zero.headline).toContain('败场 0 最多')
    const lists = [
      [row('a', 20, 10), row('b', 0, 3)],
      [row('a', 0, 1), row('b', 99, 2), row('c', 5, 7)],
    ]
    for (const rows of lists) {
      const out = buildLocalRecommendation('defenses', { rows })
      const maxLoss = Math.max(...rows.map((r) => r.losses as number))
      const m = out.headline.match(/败场 (\d+) 最多/)
      expect(m, '标题必须带败场数').not.toBeNull()
      expect(Number(m![1])).toBe(maxLoss)
      const picked = rows.find((r) => out.headline.includes('「' + String(r.name) + '」'))
      expect(picked!.losses).toBe(maxLoss)
    }
  })
})

describe('#601 护盾有效性共用口径（过期 = 无护盾）', () => {
  it('isShieldActive：空/过期/恰好到期/非法均为 false，仅未来为 true', () => {
    const now = new Date('2026-06-01T00:00:00Z').getTime()
    expect(isShieldActive('', now)).toBe(false)
    expect(isShieldActive(null, now)).toBe(false)
    expect(isShieldActive('not-a-date', now)).toBe(false)
    expect(isShieldActive('2026-05-31T23:59:59Z', now)).toBe(false)
    expect(isShieldActive('2026-06-01T00:00:00Z', now)).toBe(false)
    expect(isShieldActive('2026-06-01T00:00:01Z', now)).toBe(true)
  })

  it('固定时钟下：空值、过去、恰好到期、未来各一行 → 无护盾 3 条', () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-06-01T00:00:00Z'))
    const out = buildLocalRecommendation('defenses', {
      rows: [
        row('空', 0, 1, ''),
        row('过去', 0, 2, '2026-05-31T23:59:59Z'),
        row('恰好到期', 0, 3, '2026-06-01T00:00:00Z'),
        row('未来', 0, 4, '2026-06-01T00:00:01Z'),
      ],
    })
    expect(out.evidence).toContain('共 4 条防线')
    expect(out.evidence).toContain('3 条无护盾')
  })

  it('推荐接口失败回退本地时，视图里已过期护盾与空护盾都计入无护盾', async () => {
    fetchDefenses.mockResolvedValueOnce({
      items: [row('过期', 0, 1, '2020-01-01T00:00:00Z'), row('从未', 0, 2, ''), row('有效', 0, 3, '2999-01-01T00:00:00Z')],
      total: 3,
    })
    fetchAdminRecommendation.mockRejectedValueOnce(new Error('offline'))
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    expect(wrapper.text()).toContain('本地规则引擎')
    expect(wrapper.text()).toContain('共 3 条防线，2 条无护盾')
    expect(wrapper.text()).toContain('已过期')
    wrapper.unmount()
  })
})

describe('#602 推荐请求只认最新一轮', () => {
  it('旧推荐晚成功：不得覆盖新一轮已显示的卡片', async () => {
    const dA = deferred<{ items: Row[]; total: number }>()
    const dB = deferred<{ items: Row[]; total: number }>()
    const rA = deferred<ReturnType<typeof recResp>>()
    const rB = deferred<ReturnType<typeof recResp>>()
    fetchDefenses.mockReturnValueOnce(dA.promise).mockReturnValueOnce(dB.promise)
    fetchAdminRecommendation.mockReturnValueOnce(rA.promise).mockReturnValueOnce(rB.promise)
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    dA.resolve({ items: [row('旧防线', 10, 10)], total: 1 })
    await flushPromises()
    expect(fetchAdminRecommendation).toHaveBeenCalledTimes(1)

    await refreshButton(wrapper).trigger('click')
    await flushPromises()
    expect(fetchDefenses).toHaveBeenCalledTimes(2)
    dB.resolve({ items: [row('新防线', 1, 1)], total: 1 })
    await flushPromises()
    rB.resolve(recResp('新推荐 B'))
    await flushPromises()
    expect(wrapper.find('.ai-headline').text()).toContain('新推荐 B')

    rA.resolve(recResp('旧推荐 A'))
    await flushPromises()
    expect(wrapper.find('.ai-headline').text()).toContain('新推荐 B')
    expect(wrapper.text()).not.toContain('旧推荐 A')
    expect(wrapper.find('.ai-insight-card').attributes('aria-busy')).toBe('false')
    wrapper.unmount()
  })

  it('旧推荐晚失败：不得清空新一轮有效卡片或切回本地推荐', async () => {
    const dA = deferred<{ items: Row[]; total: number }>()
    const dB = deferred<{ items: Row[]; total: number }>()
    const rA = deferred<ReturnType<typeof recResp>>()
    const rB = deferred<ReturnType<typeof recResp>>()
    fetchDefenses.mockReturnValueOnce(dA.promise).mockReturnValueOnce(dB.promise)
    fetchAdminRecommendation.mockReturnValueOnce(rA.promise).mockReturnValueOnce(rB.promise)
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    dA.resolve({ items: [row('旧防线', 10, 10)], total: 1 })
    await flushPromises()
    await refreshButton(wrapper).trigger('click')
    await flushPromises()
    dB.resolve({ items: [row('新防线', 1, 1)], total: 1 })
    await flushPromises()
    rB.resolve(recResp('新推荐 B'))
    await flushPromises()
    expect(wrapper.find('.ai-headline').text()).toContain('新推荐 B')

    rA.reject(new Error('旧请求超时'))
    await flushPromises()
    expect(wrapper.find('.ai-headline').text()).toContain('新推荐 B')
    expect(wrapper.text()).not.toContain('本地规则引擎')
    expect(wrapper.find('.ai-insight-card').attributes('aria-busy')).toBe('false')
    wrapper.unmount()
  })

  it('最新一轮推荐失败：回退本地推荐且加载态结束', async () => {
    const dA = deferred<{ items: Row[]; total: number }>()
    const dB = deferred<{ items: Row[]; total: number }>()
    const rA = deferred<ReturnType<typeof recResp>>()
    const rB = deferred<ReturnType<typeof recResp>>()
    fetchDefenses.mockReturnValueOnce(dA.promise).mockReturnValueOnce(dB.promise)
    fetchAdminRecommendation.mockReturnValueOnce(rA.promise).mockReturnValueOnce(rB.promise)
    const wrapper = mount(DefensesView, { global: { plugins: [ElementPlus] } })
    await flushPromises()
    dA.resolve({ items: [row('旧防线', 10, 10)], total: 1 })
    await flushPromises()
    await refreshButton(wrapper).trigger('click')
    await flushPromises()
    dB.resolve({ items: [row('新防线', 0, 8)], total: 1 })
    await flushPromises()
    rB.reject(new Error('推荐服务不可用'))
    await flushPromises()
    expect(wrapper.text()).toContain('本地规则引擎')
    expect(wrapper.find('.ai-headline').text()).toContain('防线「新防线」')
    expect(wrapper.find('.ai-insight-card').attributes('aria-busy')).toBe('false')
    rA.resolve(recResp('旧推荐 A'))
    await flushPromises()
    expect(wrapper.find('.ai-headline').text()).toContain('防线「新防线」')
    expect(wrapper.text()).not.toContain('旧推荐 A')
    wrapper.unmount()
  })
})
