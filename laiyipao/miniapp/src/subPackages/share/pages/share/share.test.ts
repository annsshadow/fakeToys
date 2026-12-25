// Copyright (C) 2026 annsshadow
// SPDX-License-Identifier: AGPL-3.0-or-later
// @vitest-environment jsdom
/**
 * 分享码落地页闭环（接 t386 的 POST /share/resolve）。
 *
 * 可证伪：旧代码没有解析/没有落地页 → import 即红；实现后三条必绿。
 * 覆盖：成功跳关 / 服务端 400 无效码提示 / 缺码提示 / 网络失败提示。
 */
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import Share from './share.vue'
import * as api from '@/api/client'
import { installUniMock } from '../../../../test/uni-mock'
import { triggerUniHook } from '../../../../test/uni-app-stub'
import { mountPage } from '../../../../test/page'
import { makeConfig } from '../../../../test/fixtures'

vi.mock('@/api/client', () => {
  class ApiError extends Error {
    constructor(readonly status: number, readonly code: string, message: string) {
      super(message)
      this.name = 'ApiError'
    }
  }
  return {
    ApiError,
    resolveShareCard: vi.fn(),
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
  }
})

const mockApi = vi.mocked(api, true)
const WELL_SHAPED = 'eyJsdXZlbF9pZCI6NywiVXNlcl9pZCI6MX0.QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVow'

let um: ReturnType<typeof installUniMock>

function mountShare() {
  return mountPage(Share, (store) => {
    // 已登录：落地页跳过 guestLogin，直接解析分享码
    store.loggedIn = true
  })
}

beforeEach(() => {
  um = installUniMock()
  mockApi.hasUsableToken.mockReturnValue(false)
  mockApi.fetchConfigIfVersion.mockResolvedValue({ status: 'current', config: makeConfig(), serverTimeMs: 0 } as any)
  mockApi.fetchWallet.mockResolvedValue({ coin: 0, gem: 0, energy: 0, keys: 0, tokens: {} } as any)
  mockApi.fetchMe.mockResolvedValue({ user_id: 7, build: null, build_rating: null, power: 0 } as any)
  mockApi.resolveShareCard.mockResolvedValue({ code: WELL_SHAPED, level_id: 7, title: '第 7 关', difficulty: 2, cover: '' } as any)
})

afterEach(() => {
  vi.unstubAllGlobals()
  vi.clearAllMocks()
})

describe('pages/share/share.vue 分享码落地闭环', () => {
  it('成功解析 → 跳到返回 level_id 对应关卡', async () => {
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    expect(mockApi.resolveShareCard).toHaveBeenCalledWith(WELL_SHAPED)
    expect(um.mock.redirectTo).toHaveBeenCalledWith({ url: '/pages/stage/stage?level=7' })
    expect(um.mock.showToast).not.toHaveBeenCalled()
  })

  it('服务端 400（无效/篡改码）→ 可读提示，不跳转', async () => {
    mockApi.resolveShareCard.mockRejectedValue(new api.ApiError(400, 'bad_input', '分享码无效'))
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith(
      expect.objectContaining({ title: '无效分享码', icon: 'none' }),
    )
    expect(um.mock.redirectTo).not.toHaveBeenCalled()
  })

  it('缺码 → 「无分享码」提示，不请求、不跳转', async () => {
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', {})
    await flushPromises()
    expect(mockApi.resolveShareCard).not.toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledWith(
      expect.objectContaining({ title: '无分享码', icon: 'none' }),
    )
    expect(um.mock.redirectTo).not.toHaveBeenCalled()
  })

  it('网络失败 → 可读提示，不跳转、不抛未捕获异常', async () => {
    mockApi.resolveShareCard.mockRejectedValue(new api.ApiError(0, 'network_error', '无法连接服务器'))
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith(
      expect.objectContaining({ title: expect.stringContaining('网络'), icon: 'none' }),
    )
    expect(um.mock.redirectTo).not.toHaveBeenCalled()
  })

  // t226 L5：网络失败后页面只有一行提示、没有任何重试入口，玩家只能退出重进。
  // 可重试的失败必须在页面上给出「重新解析」按钮，点击后重新请求。
  it('网络失败 → 页面提供「重新解析」；点击后重新请求并成功跳转', async () => {
    mockApi.resolveShareCard
      .mockRejectedValueOnce(new api.ApiError(0, 'network_error', '无法连接服务器'))
      .mockResolvedValueOnce({ code: WELL_SHAPED, level_id: 7, title: '第 7 关', difficulty: 2, cover: '' } as any)
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    expect(um.mock.redirectTo).not.toHaveBeenCalled()
    const retry = wrapper.find('.share-retry')
    expect(retry.exists()).toBe(true)
    await retry.trigger('click')
    await flushPromises()
    expect(mockApi.resolveShareCard).toHaveBeenCalledTimes(2)
    expect(um.mock.redirectTo).toHaveBeenCalledWith({ url: '/pages/stage/stage?level=7' })
  })

  // t226 L5：无效 / 过期码是确定性失败，重试没有意义，不应给重试按钮。
  it('过期码 → 不提供「重新解析」（确定性失败，重试无意义）', async () => {
    mockApi.resolveShareCard.mockRejectedValue(new api.ApiError(410, 'share_expired', '分享链接已过期'))
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    expect(wrapper.find('.share-retry').exists()).toBe(false)
  })

  // t517：过期码（410 share_expired）→ 专属「链接已过期」提示，不跳转。
  // 旧实现把它归到「网络异常」分支，断言「过期」文案必须红。
  it('过期码（410 share_expired）→ 「分享链接已过期」提示，不跳转', async () => {
    mockApi.resolveShareCard.mockRejectedValue(new api.ApiError(410, 'share_expired', '分享链接已过期'))
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    expect(um.mock.showToast).toHaveBeenCalledWith(
      expect.objectContaining({ title: '分享链接已过期', icon: 'none' }),
    )
    expect(um.mock.redirectTo).not.toHaveBeenCalled()
  })

  it('畸形码（形状不符）→ 无效分享码提示，不请求、不跳转', async () => {
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: 'not-a-share-code' })
    await flushPromises()
    expect(mockApi.resolveShareCard).not.toHaveBeenCalled()
    expect(um.mock.showToast).toHaveBeenCalledWith(
      expect.objectContaining({ title: '无效分享码', icon: 'none' }),
    )
    expect(um.mock.redirectTo).not.toHaveBeenCalled()
  })

  // t515：接口 200 但 payload 畸形（level_id 非正整数）—— 端到端核对发现的边界缺口。
  // 旧实现无条件 redirectTo → 跳到坏关卡，断言「不跳转 + 提示」必须红。
  for (const badLevel of [0, -3, undefined, '7', 1.5]) {
    it(`resolve 返回非法 level_id=${String(badLevel)} → 不跳坏关 + 可读提示`, async () => {
      mockApi.resolveShareCard.mockResolvedValue({
        code: WELL_SHAPED, level_id: badLevel, title: '第 x 关', difficulty: 2, cover: '',
      } as any)
      const { wrapper } = mountShare()
      await flushPromises()
      triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
      await flushPromises()
      expect(um.mock.redirectTo).not.toHaveBeenCalled()
      expect(um.mock.showToast).toHaveBeenCalledWith(
        expect.objectContaining({ title: expect.stringContaining('关卡'), icon: 'none' }),
      )
    })
  }

  it('同一页面 onLoad 重复触发 → 只解析/跳转一次（状态不重复消费）', async () => {
    const { wrapper } = mountShare()
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    triggerUniHook(wrapper.vm, 'onLoad', { share_code: WELL_SHAPED })
    await flushPromises()
    expect(mockApi.resolveShareCard).toHaveBeenCalledTimes(1)
    expect(um.mock.redirectTo).toHaveBeenCalledTimes(1)
  })
})
