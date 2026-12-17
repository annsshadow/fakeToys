// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：me 页把「防线拉取失败」渲染成「没有防线」。
 *
 * `loadDefenses()` 的 catch 直接 `myDefense=null; candidates=[]`，模板于是显示
 *   「尚未设置防线」+「暂时没有其他玩家的防线 · 先保存一套自己的防线…」
 * —— 玩家明明有防线、也有可挑战的对手，只是请求失败了，却被告知「什么都没有」，
 * 还可能因此重新保存一遍防线。
 *
 * 同仓 battles.vue 已经用 loadError 把「拉不到」与「真的空」分开（t222），
 * 本页是同一类缺陷的另一处。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Me from './me.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { makeConfig, makeLevel, makeSkill } from '../../test/fixtures'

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
  fetchMyEquipment: vi.fn(),
  fetchMastery: vi.fn(),
  fetchDefenses: vi.fn(),
  saveDefense: vi.fn(),
  deleteMyDefense: vi.fn(),
  challengeDefense: vi.fn(),
  fetchLevel: vi.fn(),
  fetchMyStars: vi.fn(),
  myChallengeHistory: vi.fn(),
  myDefenseChallenges: vi.fn(),
  myBattleHistory: vi.fn(),
  myBattleDetail: vi.fn(),
  myPurchases: vi.fn(),
  myRedemptions: vi.fn(),
  myOrders: vi.fn(),
  changePassword: vi.fn(),
  upgradeAccount: vi.fn(),
  updateNickname: vi.fn(),
  logout: vi.fn(),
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

function candidate(id: number) {
  return {
    id,
    user_id: 99,
    name: '对手防线',
    owner_name: '对手',
    power: 120,
    element_coverage: 3,
    wins: 1,
    losses: 0,
    snapshot_hash: 'hash-99',
    snapshot: { skills: [1] },
    shielded_until: '',
    my_attempts_today: 0,
    can_challenge: true,
    challenge_blocked: '',
  }
}

beforeEach(() => {
  installUniMock()
  // mockClear 不清 "Once" 实现队列，逐用例重置，避免上一用例的返回值漏进来。
  mockApi.fetchDefenses.mockReset()
  mockApi.fetchDefenses.mockResolvedValue({ mine: null, candidates: [], attempt_limit: 3 } as any)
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
  mockApi.fetchMyStars.mockResolvedValue({ stars: {} } as any)
  mockApi.myChallengeHistory.mockResolvedValue({ items: [] } as any)
  mockApi.myDefenseChallenges.mockResolvedValue({ items: [] } as any)
  mockApi.myBattleHistory.mockResolvedValue({ items: [] } as any)
  mockApi.myPurchases.mockResolvedValue({ items: [] } as any)
  mockApi.myRedemptions.mockResolvedValue({ items: [] } as any)
  mockApi.myOrders.mockResolvedValue({ items: [] } as any)
})

afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

async function mountMe() {
  const { wrapper } = mountPage(Me, (st) => {
    st.loggedIn = true
    st.isGuest = false
  })
  await flushPromises()
  return wrapper
}

describe('me 页防线加载失败不得伪装成空', () => {
  it('fetchDefenses 失败：显示可读原因 + alert + 重试，且不显示「尚未设置防线 / 暂时没有其他玩家的防线」', async () => {
    mockApi.fetchDefenses.mockRejectedValueOnce(new Error('网络超时'))
    const wrapper = await mountMe()

    const text = wrapper.text()
    expect(text, '拉不到 ≠ 没有防线').not.toContain('尚未设置防线')
    expect(text, '拉不到 ≠ 没有可挑战防线').not.toContain('暂时没有其他玩家的防线')
    expect(text, '必须给出可读失败原因').toContain('防线加载失败')
    expect(text, '必须带真实错误原文').toContain('网络超时')
    expect(wrapper.find('[role="alert"]').exists(), '错误必须是无障碍可读的 alert').toBe(true)
    expect(text, '必须给重试入口').toContain('重试')
  })

  it('点重试成功后：错误消失、可挑战防线出现', async () => {
    mockApi.fetchDefenses
      .mockRejectedValueOnce(new Error('网络超时'))
      .mockResolvedValueOnce({ mine: null, candidates: [candidate(5)], attempt_limit: 3 } as any)
    const wrapper = await mountMe()

    const retry = wrapper.findAll('.defenses-load-error-retry')[0]
    expect(retry, '应渲染 .defenses-load-error-retry').toBeTruthy()
    await retry!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).not.toContain('防线加载失败')
    expect(wrapper.text()).toContain('对手 的防线')
  })

  it('接口成功但确实没有防线：仍显示正常空态（错误态不能吞掉真空态）', async () => {
    const wrapper = await mountMe()
    expect(wrapper.text()).toContain('尚未设置防线')
    expect(wrapper.text()).toContain('暂时没有其他玩家的防线')
    expect(wrapper.text()).not.toContain('防线加载失败')
  })
})
