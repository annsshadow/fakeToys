// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 商城 load() 旧响应覆盖新钱包（t504-3）。
 *
 * load() 没有请求序号：购买成功 / 失败后的重拉（shop.vue:508、:527）与页面首次
 * load 可能同时在途；先发起的旧请求若后到，会把较新的钱包结果（本页 wallet ref
 * 与全局 store.wallet）覆盖回旧值，余额条显示已过期的数字。
 *
 * 本测试直接调两次 load()，让第二次先完成、第一次后完成，断言旧响应被丢弃。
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

function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => {
    resolve = res
    reject = rej
  })
  return { promise, resolve, reject }
}

const ITEM = {
  id: 8,
  code: 'shop_gem_wash',
  name: '洗练石',
  category: 'boost',
  price: { coin: 30000 },
  payload: { gem_wash_token: 1 },
  limit_per_day: 0,
  bought_today: 0,
}

function walletOf(coin: number) {
  return { coin, gem: 0, energy: 0, keys: 0, tokens: {} } as any
}

/** 余额条里金币胶囊（gem / coin / energy / keys 顺序中的第二个）。 */
function coinText(wrapper: ReturnType<typeof mountPage>['wrapper']): string {
  return wrapper.findAll('.wallet-bar .res-pill').at(1)!.text()
}

beforeEach(() => {
  installUniMock()
  mockApi.fetchConfigIfVersion.mockResolvedValue({
    status: 'modified', config: { skills: [], gems: [] } as any, serverTimeMs: 0,
  })
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [] })
  mockApi.fetchShop.mockResolvedValue([ITEM] as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('商城 load 竞态：旧响应不得覆盖新钱包（t504-3）', () => {
  it('先发的 load 后到，不得把钱包覆盖回旧值', async () => {
    const w1 = deferred<any>()
    const w2 = deferred<any>()
    mockApi.fetchWallet.mockReturnValueOnce(w1.promise).mockReturnValueOnce(w2.promise)

    const { wrapper, store } = mountPage(Shop, (s) => {
      s.loggedIn = true
      s.wallet = walletOf(0) as any
    })
    await flushPromises()

    // 第二次 load（等价于购买/失败后的重拉）与首次 load 同时在途。
    const pB = (wrapper.vm as any).load()
    w2.resolve(walletOf(60))
    await flushPromises()
    w1.resolve(walletOf(100))
    await flushPromises()
    await pB

    expect(coinText(wrapper)).toBe('60')
    expect(store.wallet.coin).toBe(60)
  })

  it('先发的 load 钱包失败后到，不得覆盖新 load 已清掉的错误提示', async () => {
    const w1 = deferred<any>()
    const w2 = deferred<any>()
    mockApi.fetchWallet.mockReturnValueOnce(w1.promise).mockReturnValueOnce(w2.promise)

    const { wrapper } = mountPage(Shop, (s) => {
      s.loggedIn = true
      s.wallet = walletOf(0) as any
    })
    await flushPromises()

    const pB = (wrapper.vm as any).load()
    w2.resolve(walletOf(60))
    await flushPromises()
    w1.reject(new Error('网络超时'))
    await flushPromises()
    await pB

    expect(wrapper.find('.wallet-error').exists()).toBe(false)
  })
})
