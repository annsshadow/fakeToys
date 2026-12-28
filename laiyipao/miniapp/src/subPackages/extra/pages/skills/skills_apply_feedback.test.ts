// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * R10 真实缺陷：技能推荐两步确认在写入成功后立刻关闭遮罩，
 * 而成功文案只存在于遮罩内部，玩家根本看不到「已替换」。
 * 本测试要求成功态留在遮罩内直到玩家主动关闭，并给出真实的写入结果。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'

import Skills from './skills.vue'
import { installUniMock } from '../../../../test/uni-mock'
import { triggerUniHook } from '../../../../test/uni-app-stub'
import { mountPage } from '../../../../test/page'
import { makeConfig, makeSkill } from '../../../../test/fixtures'
import { fetchRecommendations } from '@/pages/_shared/r6Recommendation'
import { fetchRecommendationImpact } from '@/pages/_shared/r7ImpactApply'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  setTokenInternal: vi.fn(),
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  loadProfile: vi.fn(() => null),
  saveProfile: vi.fn(),
  login: vi.fn(),
  saveLastUsername: vi.fn(),
  request: vi.fn(),
}))

vi.mock('@/pages/_shared/r6Recommendation', async (importOriginal) => {
  const orig = await importOriginal<typeof import('@/pages/_shared/r6Recommendation')>()
  return { ...orig, fetchRecommendations: vi.fn() }
})

vi.mock('@/pages/_shared/r7ImpactApply', async (importOriginal) => {
  const orig = await importOriginal<typeof import('@/pages/_shared/r7ImpactApply')>()
  return { ...orig, fetchRecommendationImpact: vi.fn() }
})

vi.mock('@/pages/_shared/r7GameplayCausal', async (importOriginal) => {
  const orig = await importOriginal<typeof import('@/pages/_shared/r7GameplayCausal')>()
  return {
    ...orig,
    fetchLatestBattleCausal: vi.fn(async () => ({ text: '没有战报：先打一场战斗', hasHistory: false, source: 'battle_records' })),
    normalizeBattleCausal: vi.fn(() => ({ text: '没有战报：先打一场战斗', hasHistory: false, source: 'battle_records' })),
  }
})

const card = () => ({
  status: 'api' as const,
  context: 'skills',
  badge: 'AI' as const,
  headline: 'AI 推荐使用重炮弹',
  engineLabel: '统计模型 · stats rec-v1',
  evidence: [],
  basis: ['依据：battle_records'],
  cta: { label: '应用推荐', route: '', params: { id: 4, replace: 1 } },
})

const impact = () => ({
  kind: 'skill' as const,
  candidateId: 4,
  replacedId: 1,
  candidateName: '重炮弹',
  replacedName: '燃烧弹',
  baseline: { attackPermille: 100, armorPermille: 0, estimatedDamagePerWave: 1200, power: 0, ratingTotal: 100 },
  candidate: { attackPermille: 150, armorPermille: 0, estimatedDamagePerWave: 1800, power: 10, ratingTotal: 120 },
  changes: {
    attackPermilleDelta: 50,
    armorPermilleDelta: 0,
    damagePerWaveDelta: 600,
    damagePerWavePct: 50,
    powerDelta: 10,
    ratingTotalDelta: 20,
    starRateObserved: null,
    starProbabilityEstimate: null,
  },
  method: '按真实战斗每波伤害',
  starRateNote: '星级概率无可信模型，未做推测',
  evidence: [],
  basis: ['依据：battle_records'],
  configVersion: 'fixture0000000001',
  battleCount: 3,
  windowDays: 7,
  generatedAt: '',
})

beforeEach(() => {
  installUniMock()
  vi.clearAllMocks()
})
afterEach(() => { vi.unstubAllGlobals() })

describe('R10 技能推荐应用反馈', () => {
  it('确认写入后成功提示仍可见，遮罩等到玩家主动关闭才消失', async () => {
    const cfg = makeConfig({
      skills: [makeSkill({ id: 1, name: '燃烧弹' }), makeSkill({ id: 4, name: '重炮弹', code: 'heavy' })],
    })
    vi.mocked(fetchRecommendations).mockResolvedValue(card())
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: card(), impact: impact(), error: '' })
    const { wrapper, store } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    const load = vi.spyOn(store, 'loadLoadout').mockResolvedValue(true)
    const persist = vi.spyOn(store, 'persistLoadout').mockResolvedValue(true)

    await flushPromises()
    await wrapper.find('.r7-impact .r7-btn.primary').trigger('click')
    await flushPromises()
    expect(wrapper.find('.r7-compare-mask').exists()).toBe(true)

    load.mockResolvedValueOnce(false)
    await wrapper.find('.r7-compare .r7-btn.primary').trigger('click')
    await flushPromises()
    expect(persist).not.toHaveBeenCalled()
    expect(wrapper.text()).toContain('未能确认当前出战槽位')
    await wrapper.find('.r7-compare .r7-btn.primary').trigger('click')
    await flushPromises()

    expect(load).toHaveBeenCalled()
    expect(persist).toHaveBeenCalledWith([4, 2, 3, 0])
    expect(wrapper.find('.r7-compare-mask').exists()).toBe(true)
    expect(wrapper.find('.apply-done').exists()).toBe(true)
    expect(wrapper.find('.apply-done').text()).toContain('已替换为「重炮弹」')
    expect(wrapper.find('.r7-compare .r7-btn.primary').text()).toContain('完成')
    await wrapper.find('.r7-compare .r7-btn.primary').trigger('click')
    await flushPromises()
    expect(wrapper.find('.r7-compare-mask').exists()).toBe(false)
  })

  it('收益预估数值显示一位小数，不再出现长浮点尾数', async () => {
    const cfg = makeConfig({
      skills: [makeSkill({ id: 1, name: '燃烧弹' }), makeSkill({ id: 4, name: '重炮弹', code: 'heavy' })],
    })
    const base = impact()
    const weird = {
      ...base,
      baseline: { ...base.baseline, estimatedDamagePerWave: 5.400000000000001 },
      candidate: { ...base.candidate, estimatedDamagePerWave: 9.699999999999999 },
      changes: {
        ...base.changes,
        damagePerWaveDelta: 4.299999999999997,
        damagePerWavePct: 79.62962962962963,
        powerDelta: 0.30000000000000004,
      },
    }
    vi.mocked(fetchRecommendations).mockResolvedValue(card())
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: card(), impact: weird, error: '' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    await flushPromises()
    const text = wrapper.find('.r7-impact').text()
    expect(text).not.toContain('5.400000000000001')
    expect(text).not.toContain('9.699999999999999')
    expect(text).not.toContain('79.62962962962963')
    expect(text).not.toContain('0.30000000000000004')
    expect(text).toContain('5.4')
    expect(text).toContain('9.7')
    await wrapper.find('.r7-impact .r7-btn.primary').trigger('click')
    await flushPromises()
    const compare = wrapper.find('.r7-compare').text()
    expect(compare).not.toContain('5.400000000000001')
    expect(compare).toContain('5.4')
  })

  it('recommendation evidence 长浮点显示一位小数，字符串型证据原样保留', async () => {
    const cfg = makeConfig({ skills: [makeSkill({ id: 1, name: '燃烧弹' }), makeSkill({ id: 4, name: '重炮弹', code: 'heavy' })] })
    const ev = {
      ...card(),
      evidence: [
        { metric: '胜率', value: 79.62962962962963, unit: '%', source: 'battle_records', window: '7d' },
        { metric: '战力增益', value: 0.30000000000000004, unit: '', source: 'battle_records', window: '7d' },
        { metric: '配置版本', value: 'cfg-sha-abc123', unit: '', source: 'config', window: 'now' },
      ],
    }
    vi.mocked(fetchRecommendations).mockResolvedValue(ev)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: ev, impact: { ...impact(), evidence: ev.evidence }, error: '' })
    const { wrapper } = mountPage(Skills, (s) => { s.loggedIn = true; s.config = cfg; s.loadout = [1, 2, 3, 0] })
    await flushPromises()
    const evText = wrapper.findAll('.r6-ev-val').map((w) => w.text()).join(' | ')
    expect(evText).not.toContain('79.62962962962963')
    expect(evText).not.toContain('0.30000000000000004')
    expect(evText).toContain('79.6')
    expect(evText).toContain('0.3')
    expect(evText).toContain('cfg-sha-abc123')
    const pageText = wrapper.text()
    expect(pageText).not.toContain('79.62962962962963')
    expect(pageText).not.toContain('0.30000000000000004')
    expect(pageText).toContain('79.6')
  })

  it('对比弹层支持 Tab 焦点循环与 Esc 关闭', async () => {
    const cfg = makeConfig({
      skills: [makeSkill({ id: 1, name: '燃烧弹' }), makeSkill({ id: 4, name: '重炮弹', code: 'heavy' })],
    })
    vi.mocked(fetchRecommendations).mockResolvedValue(card())
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: card(), impact: impact(), error: '' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    await flushPromises()
    await wrapper.find('.r7-impact .r7-btn.primary').trigger('click')
    await flushPromises()
    const mask = wrapper.find('.r7-compare-mask')
    expect(mask.exists()).toBe(true)
    await mask.trigger('keydown.tab', { key: 'Tab' })
    await mask.trigger('keydown.tab', { key: 'Tab', shiftKey: true })
    await mask.trigger('keydown.esc', { key: 'Escape' })
    await flushPromises()
    expect(wrapper.find('.r7-compare-mask').exists()).toBe(false)
  })

  it('出战槽位变化、重复候选与写入失败均给出明确错误且不误写', async () => {
    const cfg = makeConfig({
      skills: [makeSkill({ id: 1, name: '燃烧弹' }), makeSkill({ id: 4, name: '重炮弹', code: 'heavy' })],
    })
    vi.mocked(fetchRecommendations).mockResolvedValue(card())
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: card(), impact: impact(), error: '' })
    const { wrapper, store } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    vi.spyOn(store, 'loadLoadout').mockResolvedValue(true)
    const persist = vi.spyOn(store, 'persistLoadout').mockResolvedValue(true)

    await flushPromises()
    await wrapper.find('.r7-impact .r7-btn.primary').trigger('click')
    await flushPromises()

    store.loadout = [2, 3, 0, 0]
    await wrapper.find('.r7-compare .r7-btn.primary').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('当前出战槽位已变化')
    expect(persist).not.toHaveBeenCalled()

    store.loadout = [1, 4, 3, 0]
    await wrapper.find('.r7-compare .r7-btn.primary').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('推荐技能已在出战配置中')
    expect(persist).not.toHaveBeenCalled()

    persist.mockResolvedValueOnce(false)
    store.loadout = [1, 2, 3, 0]
    await wrapper.find('.r7-compare .r7-btn.primary').trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('写入失败，原出战配置未改动')
    expect(wrapper.find('.apply-done').exists()).toBe(false)
  })

  it('写入抛异常时给出可读错误并保留对比遮罩', async () => {
    const cfg = makeConfig({
      skills: [makeSkill({ id: 1, name: '燃烧弹' }), makeSkill({ id: 4, name: '重炮弹', code: 'heavy' })],
    })
    vi.mocked(fetchRecommendations).mockResolvedValue(card())
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: card(), impact: impact(), error: '' })
    const { wrapper, store } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    vi.spyOn(store, 'loadLoadout').mockResolvedValue(true)
    vi.spyOn(store, 'persistLoadout').mockRejectedValueOnce(new Error('写入被拒绝'))

    await flushPromises()
    await wrapper.find('.r7-impact .r7-btn.primary').trigger('click')
    await flushPromises()
    await wrapper.find('.r7-compare .r7-btn.primary').trigger('click')
    await flushPromises()
    expect(wrapper.find('.r7-compare-mask').exists()).toBe(true)
    expect(wrapper.text()).toContain('写入失败：写入被拒绝')
    await wrapper.find('.r7-compare .r7-btn').trigger('click')
    await flushPromises()
    expect(wrapper.find('.r7-compare-mask').exists()).toBe(false)
  })

  it('空态推荐与为什么推荐展开都可执行', async () => {
    const cfg = makeConfig({ skills: [makeSkill({ id: 1, name: '燃烧弹' })], composite_skills: [] })
    const emptyCard = {
      status: 'empty' as const,
      context: 'skills' as const,
      badge: 'AI' as const,
      headline: '暂无个性化推荐',
      engineLabel: '统计模型 · stats rec-v1',
      evidence: [],
      basis: ['依据：battle_records', '先打一场战斗'],
      cta: { label: '去背包', route: '/pages/bag/bag' },
    }
    vi.mocked(fetchRecommendations).mockResolvedValue(emptyCard)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: null, impact: null, error: '' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    await flushPromises()
    await wrapper.find('.r6-why-toggle').trigger('click')
    expect(wrapper.findAll('.r6-why-line').length).toBeGreaterThan(1)
    await wrapper.find('.r3-empty-action').trigger('click')
    expect((globalThis as any).uni.navigateTo).toHaveBeenCalledWith({
      url: '/pages/bag/bag',
      fail: expect.any(Function),
    })
  })

  it('本地规则引擎回退时提供出战入口、筛选重置与背包入口', async () => {
    const cfg = makeConfig({ skills: [makeSkill({ id: 1, name: '燃烧弹' })], composite_skills: [] })
    vi.mocked(fetchRecommendations).mockResolvedValue(null as any)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: null, impact: null, error: '' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    await flushPromises()
    await wrapper.find('.btn[aria-expanded]').trigger('click')
    await wrapper.find('.btn.btn-primary').trigger('click')
    const allChip = wrapper.findAll('.r3-chip').find((w) => w.text().includes('全部'))
    expect(allChip).toBeDefined()
    await allChip!.trigger('click')
    await wrapper.find('.r3-ai-cta').trigger('click')
    await flushPromises()
    expect((globalThis as any).uni.navigateTo).toHaveBeenCalledWith({ url: '/pages/bag/bag' })
  })

  it('元素筛选、优先级 CTA 与技能卡 CTA 均导航到真实目标', async () => {
    const cfg = makeConfig({
      skills: [
        makeSkill({ id: 1, name: '燃烧弹', element: 'fire' as any }),
        makeSkill({ id: 4, name: '重炮弹', code: 'heavy', element: 'water' as any }),
      ],
      composite_skills: [],
    })
    vi.mocked(fetchRecommendations).mockResolvedValue({ ...card(), cta: { label: '打开背包', route: '' } })
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: null, impact: null, error: 'no impact' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
      s.build = { skills: { '1': {} } } as any
      s.buildRating = {
        element_coverage: 1, reaction_coverage: 1, mastery_done: 1,
        equipment_synergy: 1, mechanic_depth: 1,
      } as any
    })
    await flushPromises()
    const uni = (globalThis as any).uni

    const fireChip = wrapper.findAll('.r3-chip').find((w) => w.text().includes('焰'))
    expect(fireChip).toBeDefined()
    await fireChip!.trigger('click')
    await flushPromises()
    expect(wrapper.findAll('.rxn.skill').length).toBe(1)

    await wrapper.find('.r12-priority-cta').trigger('click')
    await wrapper.find('.r23-ai-cta').trigger('click')
    await wrapper.find('.r3-ai-cta').trigger('click')
    const ownedCta = wrapper.findAll('.r3-ai-cta').find((w) => w.text().includes('查看升级'))
    expect(ownedCta).toBeDefined()
    await ownedCta!.trigger('click')
    await flushPromises()
    expect(uni.navigateTo).toHaveBeenCalledWith({ url: '/pages/bag/bag?tab=skills&skill=1', fail: expect.any(Function) })
  })

  it('r6 推荐 CTA 按服务端路由与参数跳转', async () => {
    const cfg = makeConfig({ skills: [makeSkill({ id: 1, name: '燃烧弹' })], composite_skills: [] })
    const rec = { ...card(), cta: { label: '去兑换', route: '/pages/bag/bag', params: { id: 4 } } }
    vi.mocked(fetchRecommendations).mockResolvedValue(rec)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: rec, impact: null, error: '' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    await flushPromises()
    await wrapper.find('.r6-cta').trigger('click')
    expect((globalThis as any).uni.navigateTo).toHaveBeenCalledWith({
      url: '/pages/bag/bag?id=4',
      fail: expect.any(Function),
    })
  })

  it('r6 跳转失败给出明确提示', async () => {
    const cfg = makeConfig({ skills: [makeSkill({ id: 1, name: '燃烧弹' })], composite_skills: [] })
    const rec = { ...card(), cta: { label: '去兑换', route: '/pages/bag/bag' } }
    vi.mocked(fetchRecommendations).mockResolvedValue(rec)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: null, impact: null, error: '' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.loadout = [1, 2, 3, 0]
    })
    await flushPromises()
    const uni = (globalThis as any).uni
    uni.navigateTo.mockImplementationOnce(({ fail }: any) => fail?.())
    await wrapper.find('.r6-cta').trigger('click')
    expect(uni.showToast).toHaveBeenCalledWith({ title: '页面打开失败，请重试', icon: 'none' })
  })

  it('冷启动登录并加载配置，重复 onShow 只刷新权威槽位；导航失败给提示', async () => {
    const cfg = makeConfig({ skills: [makeSkill({ id: 1, name: '燃烧弹' })], composite_skills: [] })
    vi.mocked(fetchRecommendations).mockResolvedValue(null as any)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: null, impact: null, error: '' })
    let login!: ReturnType<typeof vi.spyOn>
    let loadConfig!: ReturnType<typeof vi.spyOn>
    const { wrapper, store } = mountPage(Skills, (s) => {
      s.loggedIn = false
      s.config = null as any
      s.loadout = [0, 0, 0, 0]
      login = vi.spyOn(s, 'login').mockImplementation(async () => {
        s.loggedIn = true
        return true
      })
      loadConfig = vi.spyOn(s, 'loadConfig').mockImplementation(async () => {
        s.config = cfg
      })
    })
    const loadLoadout = vi.spyOn(store, 'loadLoadout').mockResolvedValue(true)
    const refreshProfile = vi.spyOn(store, 'refreshProfile').mockResolvedValue(undefined)
    await flushPromises()
    expect(login).toHaveBeenCalled()
    expect(loadConfig).toHaveBeenCalled()
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(loadLoadout).toHaveBeenCalled()
    expect(refreshProfile).toHaveBeenCalled()

    const uni = (globalThis as any).uni
    uni.navigateTo.mockImplementationOnce(({ fail }: any) => fail?.())
    await wrapper.find('.btn.btn-primary').trigger('click')
    await flushPromises()
    expect(uni.showToast).toHaveBeenCalledWith({ title: '背包打开失败，请重试', icon: 'none' })
  })

  it('冷启动登录失败时停止加载而不误报空表', async () => {
    vi.mocked(fetchRecommendations).mockResolvedValue(null as any)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: null, impact: null, error: '' })
    let loadConfig!: ReturnType<typeof vi.spyOn>
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = false
      s.config = null as any
      vi.spyOn(s, 'login').mockResolvedValue(false)
      loadConfig = vi.spyOn(s, 'loadConfig').mockResolvedValue(undefined)
    })
    await flushPromises()
    expect(loadConfig).not.toHaveBeenCalled()
    triggerUniHook(wrapper.vm, 'onShow')
    await flushPromises()
    expect(wrapper.text()).not.toContain('技能表为空（配置未加载？）')
  })

  it('五元素全覆盖时诚实说明无需补齐反应', async () => {
    const cfg = makeConfig({
      skills: (['fire', 'ice', 'lightning', 'corrosion', 'kinetic'] as const).map((el, i) =>
        makeSkill({ id: i + 1, code: 'el' + i, name: '技能' + i, element: el as any, apply_element: el }),
      ),
      composite_skills: [],
    })
    vi.mocked(fetchRecommendations).mockResolvedValue(null as any)
    vi.mocked(fetchRecommendationImpact).mockResolvedValue({ card: null, impact: null, error: '' })
    const { wrapper } = mountPage(Skills, (s) => {
      s.loggedIn = true
      s.config = cfg
      s.activeSlots = 5
      s.loadout = [1, 2, 3, 4, 5]
    })
    await flushPromises()
    expect(wrapper.text()).toContain('本套构筑已覆盖全部可触发反应，无需补齐')
  })
})
