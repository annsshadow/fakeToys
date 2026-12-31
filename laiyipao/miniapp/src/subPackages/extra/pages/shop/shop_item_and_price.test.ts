// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #672/#673：商城道具计价与调价确认。
 * - #672 道具价格从 wallet.tokens 读取库存，按钮/确认文案/清空成本/推荐共用口径；
 * - #673 两次确认之间运营改价或改发放内容时中止本次交易，不按未确认的新价扣款。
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
let um: ReturnType<typeof installUniMock>

function shopItem(over: Record<string, unknown> = {}) {
  return {
    id: 9, code: 'shop_reset', name: '专精重铸券', category: 'boost',
    price: { mastery_reset: 2 }, payload: { mastery_reset: 1 },
    limit_per_day: 1, bought_today: 0,
    ...over,
  }
}
async function mountShop(shop: any[], wallet: any) {
  mockApi.fetchShop.mockResolvedValue(shop)
  if (wallet instanceof Error) mockApi.fetchWallet.mockRejectedValue(wallet)
  else mockApi.fetchWallet.mockResolvedValue(wallet)
  const mounted = mountPage(Shop)
  await flushPromises()
  await flushPromises()
  return mounted
}

beforeEach(() => {
  um = installUniMock()
  um.mock.showModal.mockImplementation((opts: any) => opts.success?.({ confirm: true, cancel: false }))
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  })
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: { skills: [], gems: [] } as any, serverTimeMs: 0 })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.buyItem.mockResolvedValue({} as any)
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('#672 道具计价读取 wallet.tokens', () => {
  it('持有 3 张重铸券、价格 2 张：余额充足、缺口 0、推荐可选；金币对照同样充足', async () => {
    const { wrapper } = await mountShop([shopItem()], { coin: 1000, gem: 0, energy: 0, keys: 0, tokens: { mastery_reset: 3 } })
    const vm = wrapper.vm as any
    expect(vm.canAfford(vm.items[0])).toBe(true)
    expect(vm.affordHint(vm.items[0])).toBe('余额充足')
    expect(vm.clearCost).toEqual([expect.objectContaining({ key: 'mastery_reset', cost: 2, have: 3, gap: 0 })])
    expect(vm.r3AiShop?.id).toBe(9)
    expect(wrapper.text()).toContain('买空今日限购需专精重铸券 2（够）')

    const coinItem = shopItem({ id: 10, price: { coin: 100 }, payload: { gem: 1 } })
    const coinMounted = await mountShop([coinItem], { coin: 1000, gem: 0, energy: 0, keys: 0, tokens: {} })
    expect((coinMounted.wrapper.vm as any).affordHint((coinMounted.wrapper.vm as any).items[0])).toBe('余额充足')
    wrapper.unmount()
    coinMounted.wrapper.unmount()
  })

  it('库存不足/混合定价差额/钱包加载失败时口径一致', async () => {
    const less = await mountShop([shopItem()], { coin: 0, gem: 0, energy: 0, keys: 0, tokens: { mastery_reset: 1 } })
    const vm = less.wrapper.vm as any
    expect(vm.canAfford(vm.items[0])).toBe(false)
    expect(vm.affordHint(vm.items[0])).toBe('余额不足：还差 1 专精重铸券')
    expect(vm.clearCost[0]).toEqual(expect.objectContaining({ have: 1, gap: 1 }))
    expect(vm.r3AiShop).toBe(null)
    less.wrapper.unmount()

    const mixed = shopItem({ price: { mastery_reset: 2, coin: 50 } })
    const mixedMounted = await mountShop([mixed], { coin: 40, gem: 0, energy: 0, keys: 0, tokens: { mastery_reset: 3 } })
    expect((mixedMounted.wrapper.vm as any).affordHint((mixedMounted.wrapper.vm as any).items[0])).toBe('余额不足：还差 10 金币')
    mixedMounted.wrapper.unmount()

    const failed = await mountShop([shopItem()], new Error('钱包失败'))
    expect((failed.wrapper.vm as any).affordHint((failed.wrapper.vm as any).items[0])).toBe('余额未知，以实际支付结果为准')
    failed.wrapper.unmount()
  })
})

describe('#673 确认期间调价中止交易', () => {
  it('未调价时两次确认均显示原价并下单一次', async () => {
    const item = shopItem({ price: { coin: 100 }, payload: { gem: 1 } })
    const { wrapper } = await mountShop([item], { coin: 1000, gem: 0, energy: 0, keys: 0, tokens: {} })
    await (wrapper.vm as any).doBuy((wrapper.vm as any).items[0])
    await flushPromises()
    expect(um.mock.showModal).toHaveBeenCalledTimes(2)
    expect(um.mock.showModal.mock.calls[0][0].content).toContain('100 金币')
    expect(um.mock.showModal.mock.calls[1][0].content).toContain('100 金币')
    expect(mockApi.buyItem).toHaveBeenCalledTimes(1)
    expect(mockApi.buyItem).toHaveBeenCalledWith(9)
    wrapper.unmount()
  })

  it('第一次确认后运营改价：不发 buyItem，展示新价并让玩家重新确认', async () => {
    const oldItem = shopItem({ price: { coin: 100 }, payload: { gem: 1 } })
    const newItem = shopItem({ price: { coin: 200 }, payload: { gem: 1 } })
    mockApi.fetchShop.mockResolvedValue([oldItem])
    um.mock.showModal.mockImplementation((opts: any) => {
      // 第一次确认完成后、核价前模拟运营改价
      mockApi.fetchShop.mockResolvedValue([newItem])
      opts.success?.({ confirm: true, cancel: false })
    })
    const { wrapper } = await mountShop([oldItem], { coin: 1000, gem: 0, energy: 0, keys: 0, tokens: {} })
    await (wrapper.vm as any).doBuy((wrapper.vm as any).items[0])
    await flushPromises()
    expect(um.mock.showModal).toHaveBeenCalledTimes(1)
    expect(mockApi.buyItem).not.toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledWith(expect.objectContaining({ title: '商品价格或发放内容已更新，请重新确认后购买' }))
    expect(wrapper.text()).toContain('200 金币')
    wrapper.unmount()
  })

  it('价格不变但发放内容变化时同样中止交易', async () => {
    const oldItem = shopItem({ price: { coin: 100 }, payload: { gem: 1 } })
    const newItem = shopItem({ price: { coin: 100 }, payload: { gem: 5 } })
    mockApi.fetchShop.mockResolvedValue([oldItem])
    um.mock.showModal.mockImplementation((opts: any) => {
      mockApi.fetchShop.mockResolvedValue([newItem])
      opts.success?.({ confirm: true, cancel: false })
    })
    const { wrapper } = await mountShop([oldItem], { coin: 1000, gem: 0, energy: 0, keys: 0, tokens: {} })
    await (wrapper.vm as any).doBuy((wrapper.vm as any).items[0])
    await flushPromises()
    expect(mockApi.buyItem).not.toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledWith(expect.objectContaining({ title: '商品价格或发放内容已更新，请重新确认后购买' }))
    wrapper.unmount()
  })
})
