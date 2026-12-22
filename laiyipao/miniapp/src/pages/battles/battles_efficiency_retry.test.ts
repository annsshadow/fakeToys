// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * M7（t231）：战报页效率卡加载失败时只是纯文案，没有可重试的操作。
 * 这里钉住：失败态必须给「重新加载」，点它真的重新拉取，成功后错误消失。
 */
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Battles from './battles.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../test/uni-mock'
import { mountPage } from '../../test/page'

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
  myBattleHistory: vi.fn(),
  myBattleDetail: vi.fn(),
  fetchBattleEfficiency: vi.fn(),
}))

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] } as any)
  mockApi.myBattleHistory.mockResolvedValue({ items: [], next_cursor: 0 } as any)
})

describe('battles.vue 效率卡失败可重试', () => {
  it('M7 效率拉取失败 → 显示重试，点它重新拉取后错误消失', async () => {
    mockApi.fetchBattleEfficiency.mockRejectedValueOnce(new Error('网络断了'))
    const { wrapper } = mountPage(Battles, (store) => {
      store.loggedIn = true
    })
    await flushPromises()
    expect(wrapper.text()).toContain('效率数据加载失败')
    expect(wrapper.text()).toContain('重新加载')

    mockApi.fetchBattleEfficiency.mockResolvedValueOnce({ battles: 0, buckets: [] } as any)
    const before = mockApi.fetchBattleEfficiency.mock.calls.length
    await wrapper.find('.r20-eff-retry').trigger('click')
    await flushPromises()
    expect(mockApi.fetchBattleEfficiency.mock.calls.length).toBe(before + 1)
    expect(wrapper.text()).not.toContain('效率数据加载失败')
  })
})
