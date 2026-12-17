// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：背包「阵型预设」拉取失败被渲染成「还没有预设」。
 *
 * `loadPresets()` 的 catch 直接 `presets=[]`，模板于是显示
 *   「还没有预设，点这里填名字保存一套。」
 * —— 玩家明明存过预设，只是请求失败了。更糟的是保存/应用/删除成功后都会
 * `await loadPresets()` 整表刷新：那一次失败会把刚保存成功的列表抹掉，
 * 玩家看着「✓ 已保存」却找不到那套预设，只会再存一遍（造出重复预设）。
 *
 * 判据与已修的 battles.vue / me.vue / bag 宝石一致：失败如实上屏、可重试，
 * 且不能吞掉「真的没有预设」这一合法空态。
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

const preset = {
  id: 1,
  name: '元素套',
  slots: { skills: [1], equipment: [], gems: [] },
  is_current: false,
  created_at: '2026-12-01T00:00:00Z',
}

beforeEach(() => {
  installUniMock()
  // mockClear 不清 "Once" 队列：逐用例重置。
  mockApi.fetchPresets.mockReset()
  mockApi.fetchPresets.mockResolvedValue({ presets: [] } as any)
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
})

afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

describe('bag.vue 预设加载失败不得伪装成空', () => {
  it('fetchPresets 失败：显示可读原因 + alert + 重试，且不显示「还没有预设」', async () => {
    mockApi.fetchPresets.mockRejectedValueOnce(new Error('网络超时'))
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const text = wrapper.text()
    expect(text, '拉不到 ≠ 没有预设').not.toContain('还没有预设')
    expect(text, '必须给出可读失败原因').toContain('预设加载失败')
    expect(text, '必须带真实错误原文').toContain('网络超时')
    expect(wrapper.find('[role="alert"]').exists(), '错误必须是无障碍可读的 alert').toBe(true)
    expect(text, '必须给重试入口').toContain('重试')
  })

  it('点重试成功后：错误消失、预设出现', async () => {
    mockApi.fetchPresets
      .mockRejectedValueOnce(new Error('网络超时'))
      .mockResolvedValueOnce({ presets: [preset] } as any)
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const retry = wrapper.findAll('.presets-load-error-retry')[0]
    expect(retry, '应渲染 .presets-load-error-retry').toBeTruthy()
    await retry!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).not.toContain('预设加载失败')
    expect(wrapper.text()).toContain('元素套')
  })

  it('接口成功但确实没有预设：仍显示正常空态（错误态不能吞掉真空态）', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()
    expect(wrapper.text()).toContain('还没有预设')
    expect(wrapper.text()).not.toContain('预设加载失败')
  })
})
