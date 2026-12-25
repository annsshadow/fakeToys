// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 技能页（skills.vue）空态可操作性测试。
 *
 * M5（t231）：配置拉取失败时，页面只显示「技能表还没加载出来」这一行字，
 * 没有任何可点的操作 —— 玩家只能离开页面再回来。这里钉住两条性质：
 *  1. 失败态必须给出「重新加载配置」入口（而不是死路文案）；
 *  2. 点它确实重新拉取，配置到达后图鉴正常渲染。
 */
import { describe, it, expect, vi, beforeEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Skills from './skills.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { mountPage } from '../../../../test/page'
import { makeConfig } from '../../../../test/fixtures'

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
}))

const mockApi = vi.mocked(api, true)

beforeEach(() => {
  installUniMock()
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] } as any)
})

describe('skills.vue 空态可操作', () => {
  it('M5 配置加载失败 → 空态带「重新加载配置」，点它真能恢复', async () => {
    mockApi.fetchConfigIfVersion.mockRejectedValueOnce(new Error('网络断了'))
    const { wrapper } = mountPage(Skills, (store) => {
      store.config = null as any
      store.loggedIn = true
    })
    await flushPromises()
    expect(wrapper.find('.load-error-card').attributes('role')).toBe('alert')
    expect(wrapper.text()).toContain('技能配置加载失败')
    expect(wrapper.text()).not.toContain('技能表为空（配置未加载？）')
    expect(wrapper.find('.load-error-retry').text()).toContain('重试')

    mockApi.fetchConfigIfVersion.mockResolvedValueOnce({
      status: 'modified',
      config: makeConfig(),
      serverTimeMs: 0,
    } as any)
    await wrapper.find('.load-error-retry').trigger('click')
    await flushPromises()
    expect(wrapper.find('.load-error-card').exists()).toBe(false)
    expect(wrapper.text()).toContain('燃烧弹')
  })
})
