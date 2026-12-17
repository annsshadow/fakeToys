// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 真实缺陷回归：背包「阵型预设」的元素标签把服务端英文 key 直接上屏。
 *
 * `presetElements(p)` 从预设里的技能反查 `def.element`（fire/ice/…），模板却写
 *   `元素：<text v-for="el">{{ el }}</text>`
 * —— 玩家看到的是「元素：fire」，而不是「元素：焰」。同一份元素 key 在
 * 图鉴/装备/战报页都已经过 ELEMENT_NAME 翻译，只有这里漏了。
 *
 * 未知元素必须原样返回（不吞掉服务端新增种类），所以断言里同时带一个
 * `bogus` 元素。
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
  slots: { skills: [1, 5], equipment: [], gems: [] },
  is_current: false,
  created_at: '2026-12-01T00:00:00Z',
}

beforeEach(() => {
  installUniMock()
  mockApi.fetchGems.mockResolvedValue({ gems: [] } as any)
  mockApi.fetchPresets.mockResolvedValue({ presets: [preset] } as any)
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified',
    config: makeConfig({
      skills: [
        makeSkill({ id: 1, name: '燃烧弹', element: 'fire' as any }),
        makeSkill({ id: 5, name: '奇异弹', element: 'bogus' as any }),
      ],
    }),
    serverTimeMs: 0,
  } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({
    user_id: 7,
    build: { skills: { '1': { id: 1, level: 1, slot: -1 }, '5': { id: 5, level: 1, slot: -1 } } },
    build_rating: null,
    power: 9,
  } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.saveLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.fetchMyEquipment.mockResolvedValue({ items: [] } as any)
})

afterEach(() => { vi.unstubAllGlobals(); vi.clearAllMocks() })

describe('bag.vue 预设元素标签必须中文化', () => {
  it('预设里的元素 key 显示中文；未知元素原样返回', async () => {
    const { wrapper } = mountPage(Bag)
    await flushPromises()

    const text = wrapper.text()
    expect(text, '已知元素必须显示中文').toContain('元素：焰')
    expect(text, '英文 key 不得上屏').not.toContain('元素：fire')
    // 未知元素不吞掉：服务端新增种类时原样显示
    expect(text).toContain('bogus')
  })
})
