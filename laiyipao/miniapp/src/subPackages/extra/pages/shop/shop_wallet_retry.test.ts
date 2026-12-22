// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 商城钱包余额拉取失败必须可见、可重试（t975）。
 *
 * 修前 load() 里钱包失败只返回 `{ ok: false }`：不 toast、不留状态，
 * 模板把缺失余额渲染成 0 —— 与「真的没币」不可分，购买确认里的
 * 「余额充足/还差 N」也会给出误导结论。这里断言「失败提示 → 重试 →
 * 再请求一次 → 成功后余额与提示都正确」。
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
})

afterEach(() => {
  vi.clearAllMocks()
})

describe('商城钱包余额失败可重试（t975）', () => {
  it('钱包失败时显示提示与原因；点重试再请求一次，成功后余额渲染且提示消失', async () => {
    mockApi.fetchShop.mockResolvedValue([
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
    mockApi.fetchWallet
      .mockRejectedValueOnce(new Error('钱包服务超时'))
      .mockResolvedValueOnce({ coin: 100, gem: 5, energy: 0, keys: 2 } as any)

    const { wrapper } = mountPage(Shop)
    await flushPromises()

    const hint = wrapper.find('.wallet-error')
    expect(hint.exists()).toBe(true)
    expect(hint.attributes('role')).toBe('alert')
    expect(hint.text()).toContain('钱包余额加载失败')
    expect(hint.text()).toContain('钱包服务超时')

    await hint.find('.wallet-retry').trigger('click')
    await flushPromises()

    expect(mockApi.fetchWallet).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.wallet-error').exists()).toBe(false)
    const bar = wrapper.find('.wallet-bar').text()
    expect(bar).toContain('100')
    expect(bar).toContain('5')
    expect(bar).toContain('2')
  })
})
