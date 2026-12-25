// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * pages/reactions/reactions.vue 测试（P4-2 / P4-3）。
 *
 * 这两条修的是同一个根因：**能力存在但没有入口**。
 *
 *  - `/config.reactions`：服务端把 7 条反应的完整参数都下发下来了，
 *    客户端**一处都没读** → 玩家查不到「冰+雷=什么反应、伤害多少」。
 *  - `reachableReactions(elements)`：引擎里现成的函数，
 *    只有测试在调 → 玩家看不到「我这个构筑能打出哪些反应链」。
 */
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import Reactions from './reactions.vue'
import { useGameStore } from '@/store/game'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { triggerUniHook } from '../../test/uni-app-stub'
import { makeConfig } from '../../test/fixtures'
import { fetchRecommendations } from '@/pages/_shared/r6Recommendation'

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
  fetchMyReactionDamageImpact: vi.fn(),
}))

vi.mock('@/pages/_shared/r6Recommendation', async (importOriginal) => {
  const orig = await importOriginal<typeof import('@/pages/_shared/r6Recommendation')>()
  return { ...orig, fetchRecommendations: vi.fn() }
})

const mockApi = vi.mocked(api, true)

// uni mock 的句柄：本页不导航，用不到它的 API。
// （保留 installUniMock 调用即可 —— 它装的是全局 uni 替身。）

/** 反应表：与服务端 `domain.ReactionSpec` 同形状（少一个字段就会红）。 */
function reactionFixtures() {
  return [
    {
      key: 'steam_burst',
      name: '蒸汽爆发',
      base_coef: 60,
      attack_weight_pct: 300,
      status_duration_ms: 0,
      aoe_radius: 120,
      spread_stacks: 0,
      dispel_shield: true,
      amplify_pct: 0,
      armor_shred_permille: 0,
      knockback: 0,
      descr: '驱散护盾并造成溅射',
    },
    {
      key: 'overheat',
      name: '过热',
      base_coef: 55,
      attack_weight_pct: 300,
      status_duration_ms: 1500,
      aoe_radius: 90,
      spread_stacks: 0,
      dispel_shield: false,
      amplify_pct: 0,
      armor_shred_permille: 0,
      knockback: 0,
      descr: '眩晕并造成溅射',
    },
  ]
}

function reactionFixturesWithAmplify() {
  return [
    ...reactionFixtures(),
    {
      key: 'superconduct',
      name: '超导',
      base_coef: 50,
      attack_weight_pct: 250,
      status_duration_ms: 4000,
      aoe_radius: 0,
      spread_stacks: 0,
      dispel_shield: false,
      amplify_pct: 600, // 服务端契约：600‰ = +60%
      armor_shred_permille: 0,
      knockback: 0,
      descr: '受击伤害 +60%',
    },
  ]
}

function reactionFixturesWithSpread() {
  return [
    ...reactionFixtures(),
    {
      key: 'corrosion_spread',
      name: '腐蚀扩散',
      base_coef: 35,
      attack_weight_pct: 200,
      status_duration_ms: 0,
      aoe_radius: 120,
      spread_stacks: 1,
      dispel_shield: false,
      amplify_pct: 0,
      armor_shred_permille: 0,
      knockback: 0,
      descr: '造成反应伤害，并把 1 层腐蚀传播给半径 120 像素内的其他敌人（传播本身不触发新反应）',
    },
  ]
}

/** 燃烧云：aoe_radius=100 是持续火区半径，不是伤害溅射（见 server/internal/domain/elements.go ReactionBurnCloud）。 */
function reactionFixturesWithBurnCloud() {
  return [
    ...reactionFixtures(),
    {
      key: 'burn_cloud',
      name: '燃烧云',
      base_coef: 40,
      attack_weight_pct: 250,
      status_duration_ms: 0,
      aoe_radius: 100,
      spread_stacks: 0,
      dispel_shield: false,
      amplify_pct: 0,
      armor_shred_permille: 0,
      knockback: 0,
      descr: '造成反应伤害，并以命中点为中心生成半径 100 像素、持续 4 秒的燃烧云（每秒造成该次反应伤害的 50%）',
    },
  ]
}

async function mountReactions(
  elements: 'fire_ice' | 'fire_only' = 'fire_ice',
  reactions = reactionFixtures(),
) {
  const pinia = createPinia()
  setActivePinia(pinia)
  const cfg = makeConfig({
    reactions: reactions as never,
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: cfg,
    serverTimeMs: 0,
  })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 1, energy: 1, keys: 1, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({
    user_id: 7,
    build: { skills: {}, equipment: [], mastery_nodes: [] },
    build_rating: {},
    power: 0,
    max_stage: 1,
    account: { created_at: '2026-01-01T00:00:00Z', last_login_at: '2026-01-02T00:00:00Z', is_guest: false, nickname: '测试' },
  })
  // 出战槽位：技能 1 = fire，技能 2 = ice（见 fixtures.makeSkill）
  // ⚠️ 字段名是 `skill_ids`（服务端 /me/loadout 的契约），不是 `loadout`。
  mockApi.fetchLoadout.mockResolvedValue({
    skill_ids: elements === 'fire_ice' ? [1, 2] : [1],
  })
  const wrapper = mount(Reactions, { global: { plugins: [pinia] } })
  await flushPromises()
  // store 是异步加载配置的，等它到位
  const store = useGameStore()
  // 配置（反应表）在 config 里 → 必须 loadConfig；
  // 出战槽位（元素）在 loadout 里 → 必须 loadLoadout。
  // 两者都不是 refreshProfile 干的，所以这里显式调。
  await store.loadConfig()
  await store.refreshProfile()
  await store.loadLoadout()
  await flushPromises()
  return wrapper
}

beforeEach(() => {
  installUniMock()
  vi.clearAllMocks()
  mockApi.hasUsableToken.mockReturnValue(false)
  mockApi.loadProfile.mockReturnValue(null)
})

describe('reactions.vue 反应图鉴', () => {
  it('展示服务端下发的全部反应与关键参数（P4-2）', async () => {
    const wrapper = await mountReactions()
    const text = wrapper.text()
    expect(text).toContain('蒸汽爆发')
    expect(text).toContain('过热')
    // 参数（这些此前客户端一处都没读）
    expect(text).toContain('系数 60')
    // 服务端契约（domain/elements.go:112-114）：attack_weight_pct 是千分比，
    // 红线 300‰ = 30%。页面顶部说明也写「权重被结构性限制在 30% 以内」，
    // 所以显示成「300%」是自相矛盾的单位错（与 amplify_pct 同类）。
    expect(text).toContain('攻击力权重 30%')
    expect(text).not.toContain('攻击力权重 300%')
    expect(text).toContain('溅射半径 120')
    expect(text).toContain('持续 1.5s')
    expect(text).toContain('驱散护盾')
    // 服务端的说明文案
    expect(text).toContain('驱散护盾并造成溅射')
    wrapper.unmount()
  })

  it('R7 空反应链提示不得谎称攻击力完全无关', async () => {
    const wrapper = await mountReactions('fire_only')
    const text = wrapper.text()
    expect(text).toContain('当前出战技能的元素凑不出任何反应链')
    expect(text).not.toContain('反应伤害与面板攻击力无关')
    expect(text).toContain('面板攻击力也有贡献')
    expect(text).toContain('30%')
    wrapper.unmount()
  })

  it('标出「我的构筑可达」的反应（P4-3：reachableReactions 此前零 UI 消费）', async () => {
    const wrapper = await mountReactions('fire_ice')
    // 引擎的 reachableReactions(fire, ice) 命中 steam_burst
    expect(wrapper.findAll('.rxn-hit').length).toBe(1)
    expect(wrapper.text()).toContain('可达')
    wrapper.unmount()
  })

  it('构筑元素凑不出反应时给出引导而不是空白', async () => {
    const wrapper = await mountReactions('fire_only')
    expect(wrapper.findAll('.rxn-hit').length).toBe(0)
    expect(wrapper.text()).toContain('凑不出任何反应链')
    wrapper.unmount()
  })

  it('amplify_pct 是千分比：显示成百分比且强度排行按千分比计算', async () => {
    const wrapper = await mountReactions('fire_ice', reactionFixturesWithAmplify())
    const text = wrapper.text()
    // 服务端 600‰ = 60%，应显示「增幅 60%」而不是「增幅 600%」
    expect(text).toContain('增幅 60%')
    expect(text).not.toContain('增幅 600%')
    // 强度排行：超导 base_coef 50 × (1 + 600/1000) = 80，不是 350
    const rows = wrapper.findAll('.sr-row')
    const sc = rows.find((r) => r.find('.sr-name')?.text() === '超导')
    expect(sc?.find('.sr-val').text()).toBe('80')
    wrapper.unmount()
  })

  it('R6 evidence 长浮点显示一位小数，字符串型证据原样保留', async () => {
    vi.mocked(fetchRecommendations).mockResolvedValue({
      status: 'api', context: 'reactions', badge: 'AI', headline: '反应构筑建议',
      engineLabel: '本地规则引擎 · 当前页面数据',
      evidence: [
        { metric: '胜率', value: 79.62962962962963, unit: '%', source: 'battle_records', window: '7d' },
        { metric: '战力增益', value: 0.30000000000000004, unit: '', source: 'battle_records', window: '7d' },
        { metric: '可达反应', value: '3/7', unit: '条', source: 'config/store', window: 'now' },
      ],
      basis: [], cta: { label: '去调整技能', route: '/subPackages/extra/pages/skills/skills', params: {} },
    })
    const wrapper = await mountReactions()
    const evText = wrapper.findAll('.r6-ev-val').map((w) => w.text()).join(' | ')
    expect(evText).not.toContain('79.62962962962963')
    expect(evText).not.toContain('0.30000000000000004')
    expect(evText).toContain('79.6')
    expect(evText).toContain('0.3')
    expect(evText).toContain('3/7')
  })

  it('R13 反应图鉴把传播半径与伤害溅射区分开，速查表也有对应列', async () => {
    const wrapper = await mountReactions('fire_ice', reactionFixturesWithSpread())
    const text = wrapper.text()
    expect(text).toContain('传播半径 120')
    expect(text).not.toContain('腐蚀扩散 当前不可达 电 + 毒 毒 + 电 造成反应伤害，并把 1 层腐蚀传播给半径 120 像素内的其他敌人（传播本身不触发新反应） 系数 35 攻击力权重 20% 溅射半径 120')
    const rows = wrapper.findAll('.mech-row')
    expect(rows[0]!.text()).toContain('传播')
    expect(rows[0]!.text()).toContain('溅射')
    const spread = rows.find((r) => r.find('.mech-name')?.text() === '腐蚀扩散')
    expect(spread?.findAll('.mech-cell')[5]?.classes()).toContain('on')
    expect(spread?.findAll('.mech-cell')[6]?.classes()).not.toContain('on')
    const steam = rows.find((r) => r.find('.mech-name')?.text() === '蒸汽爆发')
    expect(steam?.findAll('.mech-cell')[6]?.classes()).toContain('on')
    wrapper.unmount()
  })

  it('燃烧云的 aoe_radius 是持续火区半径：图鉴不得写成溅射，速查表标为火区', async () => {
    const wrapper = await mountReactions('fire_ice', reactionFixturesWithBurnCloud())
    const text = wrapper.text()
    // 旧实现按 spread_stacks === 0 一律当溅射，会把火区半径说成「溅射半径 100」。
    expect(text).toContain('火区半径 100')
    expect(text).not.toContain('溅射半径 100')
    expect(wrapper.find('.mech-head').text()).toContain('火区')

    const rows = wrapper.findAll('.mech-row')
    const cloud = rows.find((r) => r.find('.mech-name')?.text() === '燃烧云')
    const cloudCells = cloud!.findAll('.mech-cell')
    expect(cloudCells[6]?.classes()).not.toContain('on') // 不点亮「溅射」
    expect(cloudCells[7]?.classes()).toContain('on') // 点亮「火区」

    // 真正的即时范围伤害反应仍归为溅射，不因这次修正被误伤。
    const steam = rows.find((r) => r.find('.mech-name')?.text() === '蒸汽爆发')
    const steamCells = steam!.findAll('.mech-cell')
    expect(steamCells[6]?.classes()).toContain('on')
    expect(steamCells[7]?.classes()).not.toContain('on')
    wrapper.unmount()
  })
})

describe('H1 失败态不得冒充空态/结论（t226 审计 / t231）', () => {
  it('配置加载失败：显示错误卡与重试，不得断言「凑不出任何反应链」', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    mockApi.fetchConfigIfVersion.mockRejectedValue(new Error('网络断了'))
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2] })
    const wrapper = mount(Reactions, { global: { plugins: [pinia] } })
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('反应数据加载失败')
    expect(text).toContain('重试')
    expect(text).not.toContain('凑不出任何反应链')

    // 重试能真正恢复，而不是只换个文案。
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: makeConfig({ reactions: reactionFixtures() as never }),
      serverTimeMs: 0,
    })
    await wrapper.find('.load-error-retry').trigger('click')
    await flushPromises()
    expect(wrapper.text()).not.toContain('反应数据加载失败')
    expect(wrapper.text()).toContain('蒸汽爆发')
    wrapper.unmount()
  })

  it('构筑加载失败：说「无法判断」，不得断言「凑不出任何反应链」', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: makeConfig({ reactions: reactionFixtures() as never }),
      serverTimeMs: 0,
    })
    mockApi.fetchLoadout.mockRejectedValue(new Error('loadout 500'))
    const wrapper = mount(Reactions, { global: { plugins: [pinia] } })
    await flushPromises()
    const text = wrapper.text()
    expect(text).toContain('构筑加载失败')
    expect(text).not.toContain('凑不出任何反应链')
    wrapper.unmount()
  })

  it('t624 首屏 onLoad+onMounted 双入口单飞：三接口各只发 1 次', async () => {
    const pinia = createPinia()
    setActivePinia(pinia)
    mockApi.fetchConfigIfVersion.mockResolvedValue({
      status: 'modified',
      config: makeConfig({ reactions: reactionFixtures() as never }),
      serverTimeMs: 0,
    })
    mockApi.fetchWallet.mockResolvedValue({ coin: 0, gem: 0, energy: 0, keys: 0, tokens: {} })
    mockApi.fetchMe.mockResolvedValue({
      user_id: 7,
      build: { skills: {}, equipment: [], mastery_nodes: [] },
      build_rating: {},
      power: 0,
      max_stage: 1,
      account: { created_at: '2026-01-01T00:00:00Z', last_login_at: '2026-01-02T00:00:00Z', is_guest: false, nickname: '测试' },
    })
    mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1, 2] })
    mockApi.fetchMyReactionDamageImpact.mockResolvedValue({
      window_days: 30,
      window_from: '2026-01-01',
      window_to: '2026-01-30',
      excluded_old_battles: 0,
      items: [],
    })
    const wrapper = mount(Reactions, { global: { plugins: [pinia] } })
    // H5 上 onLoad 与 onMounted 都会触发；stub 不自动触发 onLoad，这里手动补上双入口。
    triggerUniHook(wrapper.vm, 'onLoad')
    await flushPromises()
    expect(mockApi.fetchConfigIfVersion).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchLoadout).toHaveBeenCalledTimes(1)
    expect(mockApi.fetchMyReactionDamageImpact).toHaveBeenCalledTimes(1)
    wrapper.unmount()
  })
})
