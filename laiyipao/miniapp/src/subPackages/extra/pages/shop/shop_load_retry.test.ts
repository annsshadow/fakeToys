// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 商城加载失败必须可重试（t971）。
 *
 * 修前 shop.vue 的失败分支只有「加载失败：…」一行文案；
 * 空态反而有「重新加载商城」。失败时用户没有重试入口。
 * 这里断言「错误卡（role=alert）→ 点重试 → 再请求一次 → 成功后渲染商品」。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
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
  mockApi.fetchWallet.mockResolvedValue({ coin: 0, gem: 0, energy: 0, keys: 0 } as any)
})

afterEach(() => {
  vi.clearAllMocks()
})

describe('商城加载失败可重试（t971）', () => {
  it('失败时显示错误卡与原因；点重试再请求一次，成功后渲染商品', async () => {
    mockApi.fetchShop
      .mockRejectedValueOnce(new Error('商城维护中'))
      .mockResolvedValueOnce([
        {
          id: 9,
          code: 'shop_gem',
          name: '随机宝石',
          category: 'gem',
          price: { gem: 60 },
          payload: { gem_instance: 1 },
          limit_per_day: 3,
          bought_today: 0,
        },
      ] as any)

    const { wrapper } = mountPage(Shop)
    await flushPromises()

    const card = wrapper.find('.load-error-card')
    expect(card.exists()).toBe(true)
    expect(card.attributes('role')).toBe('alert')
    expect(card.text()).toContain('商城加载失败')
    expect(card.text()).toContain('商城维护中')

    await card.find('.load-error-retry').trigger('click')
    await flushPromises()

    expect(mockApi.fetchShop).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.load-error-card').exists()).toBe(false)
    expect(wrapper.find('.shop-row').text()).toContain('随机宝石')
  })
})
