// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * #649：周期已签满时状态加载中与 POST already 的竞态。
 * 不得凭「canSign 默认 true」发出 POST 并伪造「今日已签到、还差 7 天满签」。
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Signin from './signin.vue'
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
  fetchTasks: vi.fn(),
  signIn: vi.fn(),
  claimTask: vi.fn(),
  redeem: vi.fn(),
  fetchSignInCalendar: vi.fn(),
  fetchSignInStatus: vi.fn(),
  offlineRewardStatus: vi.fn(),
  claimOfflineReward: vi.fn(),
}))
const mockApi = vi.mocked(api, true)
function deferred<T>() {
  let resolve!: (v: T) => void
  let reject!: (e: unknown) => void
  const promise = new Promise<T>((res, rej) => { resolve = res; reject = rej })
  return { promise, resolve, reject }
}

beforeEach(() => {
  installUniMock()
  mockApi.guestLogin.mockResolvedValue({
    access_token: 'a', refresh_token: 'r', expires_at: '',
    user: { id: 7, nickname: '我', avatar_url: '', is_guest: true, status: 1 },
  } as any)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'modified', config: {} as any, serverTimeMs: 0 })
  mockApi.fetchWallet.mockResolvedValue({ coin: 1, gem: 2, energy: 3, keys: 4, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 9 } as any)
  mockApi.fetchLoadout.mockResolvedValue({ skill_ids: [1] } as any)
  mockApi.fetchTasks.mockResolvedValue({ items: [] } as any)
  mockApi.fetchSignInCalendar.mockResolvedValue({ days: [] } as any)
  mockApi.offlineRewardStatus.mockResolvedValue({ coin: 0, elapsed_hours: 0, cap_hours: 12, last_claim_at: '' } as any)
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.resetAllMocks()
})

describe('#649 已签满周期的状态竞态', () => {
  it('状态慢于点击时禁用签到、不发 POST；状态返回 7/7、今日未签时显示周期已完成', async () => {
    const statusD = deferred<any>()
    mockApi.fetchSignInStatus.mockReturnValueOnce(statusD.promise)
    mockApi.signIn.mockResolvedValue({ already: true } as any)
    const { wrapper } = mountPage(Signin)
    await flushPromises()

    const btn = wrapper.find('.btn-primary')
    expect(btn.attributes('aria-disabled')).toBe('true')
    expect(btn.text()).toContain('状态加载中')
    // 直接函数级调用也必须被守卫拦住
    await (wrapper.vm as any).doSignIn()
    await flushPromises()
    expect(mockApi.signIn).not.toHaveBeenCalled()

    statusD.resolve({ claimed_count: 7, signed_today: false, can_sign: false })
    await flushPromises()
    expect(wrapper.find('.r3-kpi-num').text()).toContain('7/7')
    expect(wrapper.text()).toContain('七日签到已完成')
    expect(wrapper.text()).not.toContain('今日已签到')
    expect(wrapper.text()).not.toContain('还差 7 天满签')
    wrapper.unmount()
  })

  it('POST 返回 already 时重新回读权威状态，周期签满显示 7/7 而不是「今日已签到、还差 7 天」', async () => {
    mockApi.fetchSignInStatus
      .mockResolvedValueOnce({ claimed_count: 2, signed_today: false, can_sign: true } as any)
      .mockResolvedValueOnce({ claimed_count: 7, signed_today: false, can_sign: false } as any)
    mockApi.signIn.mockResolvedValue({ already: true } as any)
    const { wrapper } = mountPage(Signin)
    await flushPromises()
    expect(mockApi.signIn).not.toHaveBeenCalled()

    await wrapper.find('.btn-primary').trigger('click')
    await flushPromises()
    expect(mockApi.fetchSignInStatus).toHaveBeenCalledTimes(2)
    expect(wrapper.find('.r3-kpi-num').text()).toContain('7/7')
    expect(wrapper.text()).toContain('七日签到已完成')
    expect(wrapper.text()).not.toContain('今日已签到')
    expect(wrapper.text()).not.toContain('还差 7 天满签')
    expect(wrapper.find('.btn-primary').attributes('aria-label')).toBe('七日签到已完成')
    wrapper.unmount()
  })
})
