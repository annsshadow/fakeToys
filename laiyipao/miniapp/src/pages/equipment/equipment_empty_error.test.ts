// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * M6（t231）：装备页空态不得把「加载失败」说成「服务端配置尚未下发」。
 *
 * 之前 /config 拉取失败只弹一个 toast，页面留下的空态写的是
 * 「服务端配置尚未下发」+ 去关卡看掉落 —— 玩家会以为服务端没数据，
 * 而真正原因是网络失败，且页面上没有重试入口。
 */
import { describe, it, expect, vi, beforeEach } from 'vitest'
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
}))

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] } as any)
})

describe('equipment.vue 空态语义', () => {
  it('M6 配置加载失败 → 明说失败并可重试，不说「服务端配置尚未下发」', async () => {
    mockApi.fetchConfigIfVersion.mockRejectedValueOnce(new Error('网络断了'))
    const { wrapper } = mountPage(Equipment, (store) => {
      store.config = null as any
      store.loggedIn = true
    })
    await flushPromises()
    expect(wrapper.find('.load-error-card').attributes('role')).toBe('alert')
    expect(wrapper.text()).toContain('装备配置加载失败')
    expect(wrapper.text()).not.toContain('服务端配置尚未下发')
    expect(wrapper.text()).not.toContain('装备表为空（配置未加载？）')
    expect(wrapper.find('.load-error-retry').text()).toContain('重试')

    mockApi.fetchConfigIfVersion.mockResolvedValueOnce({
      status: 'modified',
      config: makeConfig(),
      serverTimeMs: 0,
    } as any)
    await wrapper.find('.load-error-retry').trigger('click')
    await flushPromises()
    expect(wrapper.find('.load-error-card').exists()).toBe(false)
  })

  it('M6 配置确实是未下发（无错误）→ 保留原「尚未下发」文案', async () => {
    const { wrapper } = mountPage(Equipment, (store) => {
      store.config = makeConfig({ equipment: [] } as any)
      store.loggedIn = true
    })
    await flushPromises()
    expect(wrapper.text()).toContain('服务端配置尚未下发')
  })
})
