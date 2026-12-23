// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 商城钱包重试与 load 的竞态（t520，t512 遗留）。
 *
 * retryWallet（shop.vue:229-242）直接调 fetchWallet，不在 loadSeq 序号体系内：
 * 它与并发的 load 交错时，先发起的旧钱包响应后到，仍会覆盖较新的 wallet /
 * store.wallet，或把已经清掉的 walletError 重新点亮。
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
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
  // once 队列不会被 clearAllMocks 清掉，用例中途失败会让下一个用例拿到错位的响应。
  mockApi.fetchWallet.mockReset()
  mockApi.fetchShop.mockReset()
})

describe('商城钱包重试与 load 竞态（t520）', () => {
  it('重试失败后，先发起的 load 钱包成功后到不得清掉错误提示或覆盖余额', async () => {
    const w1 = deferred<any>()
    const w2 = deferred<any>()
    mockApi.fetchShop.mockResolvedValue([ITEM] as any)
    mockApi.fetchWallet.mockReturnValueOnce(w1.promise).mockReturnValueOnce(w2.promise)

    const { wrapper, store } = mountPage(Shop, (s) => {
      s.loggedIn = true
      s.wallet = walletOf(0) as any
    })
    await flushPromises()

    const pRetry = (wrapper.vm as any).retryWallet()
    w2.reject(new Error('重试失败'))
    await flushPromises()
    expect(wrapper.find('.wallet-error').exists()).toBe(true)

    // 首次 load 的钱包此时才成功：它比重试更旧，不得清掉错误或写 100。
    w1.resolve(walletOf(100))
    await flushPromises()
    await pRetry

    expect(wrapper.find('.wallet-error').exists()).toBe(true)
    expect(coinText(wrapper)).toBe('0')
    expect(store.wallet.coin).toBe(0)
  })

  it('重试先完成、load 钱包后到时，不得把余额覆盖回旧值', async () => {
    const w1 = deferred<any>()
    const w2 = deferred<any>()
    mockApi.fetchShop.mockResolvedValue([ITEM] as any)
    mockApi.fetchWallet.mockReturnValueOnce(w1.promise).mockReturnValueOnce(w2.promise)

    const { wrapper, store } = mountPage(Shop, (s) => {
      s.loggedIn = true
      s.wallet = walletOf(0) as any
    })
    await flushPromises()

    const pRetry = (wrapper.vm as any).retryWallet()
    w2.resolve(walletOf(60))
    await flushPromises()
    w1.resolve(walletOf(100))
    await flushPromises()
    await pRetry

    expect(coinText(wrapper)).toBe('60')
    expect(store.wallet.coin).toBe(60)
  })
})
