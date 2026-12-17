// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：me.vue「最近战报 → 详情」面板把服务端下发的元素/反应
 * **英文 key** 直接上屏（`fire 3、ice 2`/`steam_burst 1`），
 * 玩家看到的是 fire/steam_burst 而不是「焰/蒸汽爆发」。
 *
 * 同一份数据 battles.vue 已经用 ELEMENT_NAME + /config.reactions 翻成中文，
 * me.vue 却漏了这一步。未知 key 仍须原样返回（不吞掉服务端新增种类）。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Me from './me.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { triggerUniHook } from '../../test/uni-app-stub'
import { mountPage } from '../../test/page'
import { makeConfig, makeLevel, makeSkill } from '../../test/fixtures'
import type { DefenseView } from '@/game/defense'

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
  fetchDefenses: vi.fn(),
  saveDefense: vi.fn(),
  challengeDefense: vi.fn(),
  deleteMyDefense: vi.fn(),
  changePassword: vi.fn(),
  logout: vi.fn(),
  updateNickname: vi.fn(),
  upgradeAccount: vi.fn(),
  fetchLevel: vi.fn(),
  fetchMyEquipment: vi.fn(),
  fetchMastery: vi.fn(),
  myChallengeHistory: vi.fn(),
  myDefenseChallenges: vi.fn(),
  myBattleHistory: vi.fn(),
  myPurchases: vi.fn(),
  myRedemptions: vi.fn(),
  myOrders: vi.fn(),
  fetchMyStars: vi.fn(),
  myBattleDetail: vi.fn(),
}))

vi.mock('@/game/defense', async (importOriginal) => {
  const actual = await importOriginal<typeof import('@/game/defense')>()
  return {
    runChallenge: vi.fn(),
    validateSnapshot: vi.fn(() => ({ ok: true })),
    isShieldActive: actual.isShieldActive,
  }
})

const mockApi = vi.mocked(api, true)

function defenseView(over: Partial<DefenseView> = {}): DefenseView {
  return {
    id: 5, name: '我的防线', owner_name: '对手', power: 100,
    element_coverage: 3, wins: 1, losses: 2,
    snapshot_hash: 'abcdef1234567890', snapshot: { skills: [1] },
    can_challenge: true, challenge_blocked: '', ...over,
  } as DefenseView
}

beforeEach(() => {
  installUniMock()
  vi.clearAllMocks()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({ levels: [makeLevel()], skills: [makeSkill({ id: 1, apply_element: '' })] }),
    serverTimeMs: 0,
  } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.fetchMyEquipment.mockResolvedValue({ items: [] } as any)
  mockApi.fetchMastery.mockResolvedValue({ points: 0, nodes: [], families: [] } as any)
  mockApi.fetchDefenses.mockResolvedValue({ mine: defenseView(), candidates: [], attempt_limit: 3 } as any)
  mockApi.fetchLevel.mockResolvedValue(makeLevel({ id: 1, waves: [] }) as any)
  mockApi.myChallengeHistory.mockResolvedValue({ items: [] } as any)
  mockApi.myDefenseChallenges.mockResolvedValue({ items: [] } as any)
  mockApi.myBattleHistory.mockResolvedValue({
    items: [{
      id: 42, level_id: 3, result: 'win', stars: 3, score: 100,
      kills: 10, leaked: 0, replay_hash: 'abc', created_at: '2026-11-01T10:00:00Z',
    }],
    next_cursor: 0,
  } as any)
  mockApi.myPurchases.mockResolvedValue({ items: [] } as any)
  mockApi.myRedemptions.mockResolvedValue({ items: [] } as any)
  mockApi.myOrders.mockResolvedValue({ items: [] } as any)
  mockApi.fetchMyStars.mockResolvedValue({ total: 0 } as any)
  // 元素 key：fire/ice/lightning → 焰/冰/电；反应 key：steam_burst → 蒸汽爆发（来自 /config.reactions）。
  // 另带一个未知 key，验证「未知原样返回、不吞掉服务端新增种类」。
  mockApi.myBattleDetail.mockResolvedValue({
    id: 42, level_id: 3, result: 'win', stars: 3, score: 100,
    kills: 10, leaked: 0, hp_left: 500, wave_reached: 8,
    duration_ms: 15000, shots: 100, hits: 90, reactions: 7, heat_max: 85,
    elements_used: { fire: 3, ice: 2, lightning: 1, brand_new_element: 4 },
    reactions_used: { steam_burst: 1, brand_new_reaction: 2 },
    // 地形 key：oil_drum/tidal_gate → 油桶/潮汐闸（TERRAIN_NAME）。
    // 另带一个未知 key，验证「未知原样返回、不吞掉服务端新增地形」。
    terrain_used: ['oil_drum', 'tidal_gate', 'brand_new_terrain'], loot: { coin: 10 }, replay_hash: 'abc',
    created_at: '2026-11-01T10:00:00Z',
  } as any)
})

afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

async function openDetail(): Promise<any> {
  const { wrapper } = mountPage(Me, (st) => {
    st.loggedIn = true
    st.isGuest = false
    st.config = makeConfig({
      levels: [makeLevel()],
      skills: [makeSkill({ id: 1, apply_element: '' })],
      reactions: [
        { key: 'steam_burst', name: '蒸汽爆发', base_coef: 60, attack_weight_pct: 300,
          status_duration_ms: 0, aoe_radius: 0, spread_stacks: 0, dispel_shield: false,
          amplify_pct: 0, armor_shred_permille: 0, knockback: 0, descr: '' },
      ],
    }) as any
  })
  triggerUniHook(wrapper.vm, 'onShow')
  await flushPromises()
  const detailBtn = wrapper.findAll('.link').find((t) => t.text() === '详情')
  expect(detailBtn, '应渲染战报「详情」入口').toBeTruthy()
  await detailBtn!.trigger('click')
  await flushPromises()
  return wrapper
}

describe('me.vue 战报详情元素/反应中文名', () => {
  it('元素使用：英文 key 翻成中文，未知 key 原样返回', async () => {
    const wrapper = await openDetail()
    const card = wrapper.findAll('.card').find((c: any) => c.text().includes('最近战报'))
    expect(card, '点击详情后应展开单局详情').toBeTruthy()
    const kv = card!.findAll('.kv').find((k: any) => k.text().includes('元素使用'))
    expect(kv, '应渲染「元素使用」字段').toBeTruthy()
    const t = kv!.text()
    // 已知元素：必须显示中文
    expect(t).toContain('焰 3')
    expect(t).toContain('冰 2')
    expect(t).toContain('电 1')
    // 英文 key 不得上屏
    expect(t).not.toMatch(/\bfire\b/)
    expect(t).not.toMatch(/\bice\b/)
    expect(t).not.toMatch(/\blightning\b/)
    // 未知种类：原样返回，不吞掉
    expect(t).toContain('brand_new_element 4')
  })

  it('反应：英文 key 按 /config.reactions 翻成中文，未知 key 原样返回', async () => {
    const wrapper = await openDetail()
    const card = wrapper.findAll('.card').find((c: any) => c.text().includes('最近战报'))
    const kv = card!.findAll('.kv').find((k: any) => k.text().includes('反应'))
    expect(kv, '应渲染「反应」字段').toBeTruthy()
    const t = kv!.text()
    expect(t).toContain('蒸汽爆发 1')
    expect(t).not.toContain('steam_burst')
    expect(t).toContain('brand_new_reaction 2')
  })

  it('地形：英文 key 翻成中文名，未知 key 原样返回', async () => {
    const wrapper = await openDetail()
    const card = wrapper.findAll('.card').find((c: any) => c.text().includes('最近战报'))
    const kv = card!.findAll('.kv').find((k: any) => k.text().includes('地形'))
    expect(kv, '应渲染「地形」字段').toBeTruthy()
    const t = kv!.text()
    // 已知地形：必须显示中文（TERRAIN_NAME，口径与 battles.vue/stage.vue 一致）
    expect(t).toContain('油桶')
    expect(t).toContain('潮汐闸')
    // 英文 key 不得上屏
    expect(t).not.toContain('oil_drum')
    expect(t).not.toContain('tidal_gate')
    // 未知地形：原样返回，不吞掉服务端新增种类
    expect(t).toContain('brand_new_terrain')
  })
})
