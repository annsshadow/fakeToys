// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
﻿// @vitest-environment jsdom
/**
 * 商城产出文案必须用「单一来源」的道具名，而不是商城私有的另一套名字。
 *
 * # 为什么这是缺陷而不是文案风格
 *
 * 同一个道具 key（revive_token / mastery_reset / gem_wash_token）在背包道具清单
 * （bag.vue）与 labels.ts 里叫「复活币 / 专精重铸券 / 宝石洗练券」，
 * 商城却各自写了「续战令 / 专精点重置 / 洗练石」。玩家在商城买到「续战令」，
 * 到背包里找「续战令」却只看到「复活币」——以为买到的不是同一样东西。
 * labels.ts 文件头注释明确把「同一个东西在两个页面叫两个名字」列为要根治的问题。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Shop from './shop.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'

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
  fetchShop: vi.fn(),
  buyItem: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified', config: { skills: [], gems: [] } as any, serverTimeMs: 0,
  })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.fetchWallet.mockResolvedValue({ coin: 52000, gem: 290, energy: 3, keys: 4, tokens: {} })
  mockApi.buyItem.mockResolvedValue({} as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

/**
 * 三件商品，payload 各带一种道具 key；商品 name 故意保留运营名（续战令等），
 * 以便断言「产出文案」用的是道具正式名——两者必须区分开。
 */
function payloadShop() {
  return [
    { id: 1, code: 'shop_retry', name: '续战令', category: 'boost',
      price: { coin: 5000 }, payload: { revive_token: 1 }, limit_per_day: 0, bought_today: 0 },
    { id: 2, code: 'shop_mastery_reset', name: '专精点重置', category: 'boost',
      price: { gem: 80 }, payload: { mastery_reset: 1 }, limit_per_day: 0, bought_today: 0 },
    { id: 3, code: 'shop_gem_wash', name: '洗练石', category: 'boost',
      price: { coin: 30000 }, payload: { gem_wash_token: 1 }, limit_per_day: 0, bought_today: 0 },
  ]
}

describe('shop.vue 产出文案与单一来源一致', () => {
  it('产出名用道具正式名（复活币/专精重铸券/宝石洗练券），不是商城私有的另一套', async () => {
    mockApi.fetchShop.mockResolvedValue(payloadShop() as any)
    const { wrapper } = mountPage(Shop)
    await flushPromises()

    // 只看产出文案行（.price-text），商品运营名在 .skill-name 不算数
    const joined = wrapper.findAll('.price-text').map((w) => w.text()).join(' | ')

    // 必须与 bag.vue / labels.ts 的单一来源一致
    expect(joined).toContain('1 复活币')
    expect(joined).toContain('1 专精重铸券')
    expect(joined).toContain('1 宝石洗练券')
    // 商城私有的旧名不得再出现在产出文案里
    expect(joined).not.toContain('1 续战令')
    expect(joined).not.toContain('1 专精点重置')
    expect(joined).not.toContain('1 洗练石')
  })
})
