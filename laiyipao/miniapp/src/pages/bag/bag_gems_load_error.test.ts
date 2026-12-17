// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：背包页把「宝石拉取失败」渲染成「还没有宝石」并引导去买。
 *
 * `loadGems()` 的 catch 写着「拉不到就当没有：这一段是附加信息」，于是
 *   ownedGems=[] ⇒ 模板显示「还没有宝石。去商城买一颗 →」
 * —— 玩家明明有宝石（甚至已佩戴），却被告知没有，还被引导去商城再买一颗。
 * 这一段也不是「附加信息」：它就是宝石页签的库存列表，佩戴/洗练都挂在上面，
 * 顶部 KPI 的「已拥有宝石」也读同一份计数。
 *
 * 判据与已修的 battles.vue / me.vue 一致：失败必须如实上屏、可重试，
 * 且不能覆盖「真的没有宝石」这一合法空态。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Bag from './bag.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { makeConfig, makeSkill } from '../../test/fixtures'

vi.mock('@/api/client', () => ({
  guestLogin: vi.fn(),
  fetchConfigIfVersion: vi.fn(),
  fetchWallet: vi.fn(),
  fetchMe: vi.fn(),
  fetchLoadout: vi.fn(),
  saveLoadout: vi.fn(),
  upgradeSkill: vi.fn(),
  fetchGems: vi.fn(),
  washGem: vi.fn(),
  equipGem: vi.fn(),
  unequipGem: vi.fn(),
  fetchPresets: vi.fn(),
  saveCurrentPreset: vi.fn(),
  deletePreset: vi.fn(),
  setCurrentPreset: vi.fn(),
  setTokenInternal: vi.fn(),
  hasUsableToken: vi.fn(() => false),
  onAuthFailure: vi.fn(() => () => {}),
  loadProfile: vi.fn(() => null),
  saveProfile: vi.fn(),
  login: vi.fn(),
  saveLastUsername: vi.fn(),
  fetchMyEquipment: vi.fn(),
  saveEquippedEquipment: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

const gem = {
  id: 7,
  gem_id: 3,
  code: 'gem_crit',
  name: '暴击石',
  descr: '暴击率提升',
  quality: 'gold',
  affixes: [{ affix: 'crit', value: 120 }],
  equipped_slot: '',
}

beforeEach(() => {
  installUniMock()
  // mockClear 不清 "Once" 队列：逐用例重置，避免上一用例的返回值漏进来。
  mockApi.fetchGems.mockReset()
  mockApi.fetchGems.mockResolvedValue({ gems: [] } as any)
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({ skills: [makeSkill({ id: 1, name: '燃烧弹', element: 'fire' as any })] }),
    serverTimeMs: 0,
  } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({
    user_id: 7,
    build: { skills: { '1': { id: 1, level: 1, slot: -1 } } },
    build_rating: null,
    power: 9,
  } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.saveLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.fetchMyEquipment.mockResolvedValue({ items: [] } as any)
  mockApi.fetchPresets.mockResolvedValue({ presets: [] } as any)
})

afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

describe('bag.vue 宝石加载失败不得伪装成空', () => {
  it('fetchGems 失败：显示可读原因 + alert + 重试，且不显示「还没有宝石」', async () => {
    mockApi.fetchGems.mockRejectedValueOnce(new Error('网络超时'))
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const text = wrapper.text()
    expect(text, '拉不到 ≠ 没有宝石').not.toContain('还没有宝石')
    expect(text, '必须给出可读失败原因').toContain('宝石加载失败')
    expect(text, '必须带真实错误原文').toContain('网络超时')
    expect(wrapper.find('[role="alert"]').exists(), '错误必须是无障碍可读的 alert').toBe(true)
    expect(text, '必须给重试入口').toContain('重试')
  })

  it('点重试成功后：错误消失、宝石行出现', async () => {
    mockApi.fetchGems
      .mockRejectedValueOnce(new Error('网络超时'))
      .mockResolvedValueOnce({ gems: [gem] } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const retry = wrapper.findAll('.gems-load-error-retry')[0]
    expect(retry, '应渲染 .gems-load-error-retry').toBeTruthy()
    await retry!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).not.toContain('宝石加载失败')
    expect(wrapper.text()).toContain('暴击石')
  })

  it('接口成功但确实没有宝石：仍显示正常空态（错误态不能吞掉真空态）', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    expect(wrapper.text()).toContain('还没有宝石')
    expect(wrapper.text()).not.toContain('宝石加载失败')
  })
})
