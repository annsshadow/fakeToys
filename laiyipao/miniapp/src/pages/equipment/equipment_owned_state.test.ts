// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 装备图鉴「已拥有」口径回归：
 *
 * 旧实现读 `store.build.equipment`（只含已装配装备），且从未拉 /me/equipment，
 * 于是未穿上的已拥有装备被标成未拥有，收集进度恒等于已装备件数。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'

import Equipment from './equipment.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'
import { makeConfig } from '../../test/fixtures'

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
  request: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

function cfg() {
  return makeConfig({
    equipment: [
      { id: 1, name: '焰纹长弓', element: 'fire', descr: '', slot: 'weapon', tier: 1, base_armor: 10, base_bonus_pct: 0, unlock_level: 1 },
      { id: 2, name: 'Armor', element: 'ice', descr: '', slot: 'armor', tier: 1, base_armor: 20, base_bonus_pct: 0, unlock_level: 1 },
      { id: 3, name: '雷击手套', element: 'lightning', descr: '', slot: 'gloves', tier: 1, base_armor: 5, base_bonus_pct: 0, unlock_level: 1 },
    ] as any,
  })
}

beforeEach(() => {
  installUniMock()
  vi.clearAllMocks()
  mockApi.request.mockRejectedValue(new Error('offline'))
})
afterEach(() => { vi.unstubAllGlobals() })

describe('equipment.vue 已拥有口径', () => {
  it('已拥有来自 /me/equipment 的 owned，而不是 build 快照里的已装配列表', async () => {
    mockApi.fetchMyEquipment.mockResolvedValue({
      items: [
        { id: 1, name: '焰纹长弓', slot: 'weapon', owned: true, equipped: false },
        { id: 2, name: 'Armor', slot: 'armor', owned: true, equipped: true },
        { id: 3, name: '雷击手套', slot: 'gloves', owned: false, equipped: false },
      ],
    } as any)
    const { wrapper } = mountPage(Equipment, (s) => {
      s.loggedIn = true
      s.config = cfg()
      s.build = { equipment: [2] }
    })
    await flushPromises()
    expect(wrapper.text()).toContain('已拥有 2/3')
    const rows = wrapper.findAll('.rxn.equip')
    expect(rows).toHaveLength(3)
    expect(rows[0]!.text()).toContain('已拥有')
    expect(rows[1]!.text()).toContain('已拥有')
    expect(rows[2]!.text()).not.toContain('已拥有')
  })

  it('/me/equipment 失败 → 如实提示持有数据加载失败，不把已拥有标成 0', async () => {
    mockApi.fetchMyEquipment.mockRejectedValue(new Error('网络中断'))
    const { wrapper } = mountPage(Equipment, (s) => {
      s.loggedIn = true
      s.config = cfg()
      s.build = { equipment: [2] }
    })
    await flushPromises()
    expect(wrapper.text()).toContain('装备持有数据加载失败')
    expect(wrapper.text()).not.toContain('已拥有 0/3')
  })
})
